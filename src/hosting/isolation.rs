//! Materialize just the approved inputs and keep their lifetime tied to settlement.
use super::*;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command as Process, Stdio},
    time::Instant,
};
mod cleanup;
mod process;
use cleanup::Cleanup;
const SETTLE: Duration = Duration::from_secs(2);
pub(super) fn run(
    cmd: &Command,
    inputs: BTreeMap<String, String>,
    cancel: &Cancellation,
    debt: &Cancellation,
) -> Result<Effect, Error> {
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    let target = cmd.argv.first().ok_or(Error::Denied)?;
    let executable = fs::metadata(target).map_err(|_| Error::Isolation)?;
    if !executable.is_file()
        || rustix::fs::accessat(
            rustix::fs::CWD,
            target.as_str(),
            rustix::fs::Access::EXEC_OK,
            rustix::fs::AtFlags::EACCESS,
        )
        .is_err()
    {
        return Err(Error::Isolation);
    }
    let mut cleanup = Cleanup::new(debt);
    let copy = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .prefix("ls-verify-")
        .tempdir_in("/tmp")
        .map_err(|_| Error::Io)?;

    let result = prepare(copy.path(), inputs).and_then(|()| {
        let mut launch = launcher(cmd, copy.path());
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let start = Instant::now();
        let child = launch.spawn().map_err(|_| Error::Isolation)?;
        drop(launch);
        process::supervise(
            child,
            start + cmd.timeout,
            cancel,
            &mut cleanup,
            &executable,
        )
    });
    cleanup.remove(copy, result, |p| fs::remove_dir_all(p))
}

fn prepare(copy: &Path, inputs: BTreeMap<String, String>) -> Result<(), Error> {
    for (name, text) in inputs {
        let path = copy.join(name);
        fs::create_dir_all(path.parent().ok_or(Error::Denied)?).map_err(|_| Error::Io)?;
        fs::write(&path, text).map_err(|_| Error::Io)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o400)).map_err(|_| Error::Io)?;
    }

    Ok(())
}
fn launcher(cmd: &Command, copy: &Path) -> Process {
    let mut process = Process::new("/usr/bin/bwrap");
    process
        .env_clear()
        .env("PATH", "/usr/bin")
        .env("LANG", "C.UTF-8")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .args([
            "--unshare-all",
            "--unshare-user",
            "--unshare-net",
            "--unshare-pid",
            "--disable-userns",
            "--new-session",
            "--die-with-parent",
            "--ro-bind",
            "/usr",
            "/usr",
            "--symlink",
            "usr/bin",
            "/bin",
            "--symlink",
            "usr/lib",
            "/lib",
            "--symlink",
            "usr/lib64",
            "/lib64",
            "--proc",
            "/proc",
            "--dev",
            "/dev",
            "--size",
            "67108864",
            "--tmpfs",
            "/tmp",
            "--size",
            "67108864",
            "--tmpfs",
            "/build",
            "--ro-bind",
        ])
        .arg(copy)
        .args([
            "/work",
            "--chdir",
            "/work",
            "--remount-ro",
            "/",
            "--",
            "/usr/bin/prlimit",
            "--as=1073741824",
            "--cpu=60",
            "--nproc=256",
            "--nofile=128",
            "--fsize=67108864",
            "--core=0",
            "--",
            "/usr/bin/sh",
            "-c",
            r#"printf 'verification-ready\n' >&2 && read -r permit && [ "$permit" = go ] && exec "$@" </dev/null"#,
            "verify",
        ])
        .args(&cmd.argv);

    process
}

#[cfg(test)]
#[test]
fn temporary_copy_failure_retains_the_owner_and_retries_only_cleanup() {
    let copy = tempfile::tempdir().unwrap();
    let path = copy.path().to_path_buf();
    fs::write(path.join("task"), "sensitive").unwrap();
    let debt = Cancellation::new();
    let mut calls = 0;
    let result = Cleanup::new(&debt).remove(
        copy,
        Ok(Effect::Checked {
            status: Status::Passed,
            stdout: String::new(),
            stderr: String::new(),
            stdout_truncated: false,
            stderr_truncated: false,
        }),
        |p| {
            calls += 1;
            assert_eq!(p, path);
            if calls == 1 {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            }
            assert!(debt.is_cancelled());
            assert!(p.join("task").exists());
            if calls == 2 {
                return Err(std::io::ErrorKind::NotFound.into());
            }
            fs::remove_dir_all(p)
        },
    );
    assert_eq!(result, Err(Error::Unknown));
    assert_eq!(calls, 3);
    assert!(!path.exists());
}
