//! Materialize just the approved inputs and keep their lifetime tied to settlement.
use super::receipt::{Decision, Observation};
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
pub(super) use cleanup::Remnant;
const SETTLE: Duration = Duration::from_secs(2);
pub(super) fn run(
    plan: Plan,
    command: Command,
    inputs: BTreeMap<String, String>,
    cancel: &Cancellation,
    debt: &Cancellation,
    roots: Option<&WorkspaceRoots>,
) -> Option<Result<CheckReceipt, Error>> {
    let mut cleanup = Cleanup::new(debt);
    cleanup.roots = roots;
    let result = execute(&command, inputs, cancel, &mut cleanup);
    cleanup.begin(Instant::now());
    #[cfg(test)]
    trials::checkpoint(trials::Event::Publishing);
    let status = cleanup.seal();
    result.map(|result| result.map(|o| CheckReceipt::new(plan, command, o, status)))
}

fn setup(stage: Setup) -> Observation {
    Observation::new(Decision::Setup(stage), Program::NotAttempted)
}

fn refused(error: Error, stage: Setup) -> Observation {
    match error {
        Error::Cancelled | Error::Conflict => Observation::new(
            Decision::Stopped(CheckStop::Cancelled),
            Program::NotAttempted,
        ),
        Error::Unknown => Observation::new(Decision::Supervision, Program::NotAttempted),
        _ => setup(stage),
    }
}

// None means the owner cannot prove release. Only a confirmed transfer of
// directory debt to the original managed binding may consume a slot with Err.
fn execute(
    cmd: &Command,
    inputs: BTreeMap<String, String>,
    cancel: &Cancellation,
    cleanup: &mut Cleanup<'_>,
) -> Option<Result<Observation, Error>> {
    if cancel.is_cancelled() {
        return Some(Ok(refused(Error::Cancelled, Setup::Snapshot)));
    }
    let Ok(mut copy) = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .prefix("ls-verify-")
        .tempdir_in("/tmp")
    else {
        return Some(Ok(setup(Setup::Snapshot)));
    };
    if cleanup.roots.is_some() {
        let Some(pin) = pin_copy(&mut copy) else {
            return Some(cleanup.unpinned(copy));
        };
        cleanup.pin = Some(pin);
        #[cfg(test)]
        trials::checkpoint(trials::Event::BeforeCopy);
    }
    let result = stage_and_launch(cmd, inputs, copy.path(), cancel, cleanup);
    let removed = cleanup.remove(copy, |p| fs::remove_dir_all(p));
    let mut observed = result?;
    if let Some(tree) = cleanup.reaping.take() {
        tree.reap(&mut observed)?;
    }
    Some(removed.map(|()| observed))
}

fn stage_and_launch(
    cmd: &Command,
    inputs: BTreeMap<String, String>,
    path: &Path,
    cancel: &Cancellation,
    cleanup: &mut Cleanup<'_>,
) -> Option<Observation> {
    let stage = || {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        prepare(path, inputs)
    };
    let staged = match cleanup.roots {
        Some(binding) => binding.admit(None, stage),
        None => stage(),
    };
    match staged {
        Err(e) => Some(refused(e, Setup::Snapshot)),
        Ok(()) => launch_copy(cmd, path, cancel, cleanup),
    }
}

fn pin_copy(copy: &mut tempfile::TempDir) -> Option<fs::File> {
    // Only the coordinator may decide that removal succeeded.
    copy.disable_cleanup(true);
    #[cfg(test)]
    if trials::checkpoint(trials::Event::FailPin(copy.path().to_owned())) {
        return None;
    }
    fs::File::open(copy.path()).ok()
}

fn launch_copy(
    cmd: &Command,
    path: &Path,
    cancel: &Cancellation,
    cleanup: &mut Cleanup<'_>,
) -> Option<Observation> {
    if !process::supported() {
        return Some(setup(Setup::Isolation));
    }
    let mut launch = launcher(cmd, path);
    let mut spawn = || {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let deadline = Instant::now() + cmd.timeout;
        launch
            .spawn()
            .map(|child| (child, deadline))
            .map_err(|_| Error::Isolation)
    };
    let result = match cleanup.roots {
        Some(binding) => binding.admit(None, spawn),
        None => spawn(),
    };
    drop(launch);
    match result {
        Ok((child, deadline)) => process::supervise(child, deadline, cancel, cleanup),
        Err(error) => Some(refused(error, Setup::Isolation)),
    }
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
    let mut process = Process::new("/usr/bin/sh");
    process
        .env_clear()
        .env("PATH", "/usr/bin")
        .env("LANG", "C.UTF-8")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .args([
            "-c",
            r#"read -r start && [ "$start" = isolate ] && exec /usr/bin/bwrap "$@""#,
            "prepare",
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
    let mut cleanup = Cleanup::new(&debt);
    let result = cleanup.remove(copy, |p| {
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
    });
    assert_eq!(result, Ok(()));
    assert_eq!(cleanup.seal(), super::Cleanup::Late);
    assert_eq!(calls, 3);
    assert!(!path.exists());
}
