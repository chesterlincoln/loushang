use super::*;
use std::os::unix::fs::PermissionsExt;
use std::{fs, process::Stdio};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::Command as Process,
};

const OUTPUT: usize = 64 * 1024;
async fn collect(mut pipe: impl AsyncRead + Unpin) -> Result<(Vec<u8>, bool), Error> {
    let mut saved = Vec::new();
    let mut truncated = false;
    let mut buf = [0; 8192];
    loop {
        let n = pipe.read(&mut buf).await.map_err(|_| Error::Io)?;
        if n == 0 {
            return Ok((saved, truncated));
        }
        let keep = n.min(OUTPUT - saved.len());
        saved.extend_from_slice(&buf[..keep]);
        truncated |= keep != n;
    }
}
fn decode((bytes, truncated): (Vec<u8>, bool)) -> (String, bool) {
    let mut text = String::from_utf8_lossy(&bytes).into_owned();
    let shortened = text.len() > OUTPUT;
    text.truncate(text.floor_char_boundary(OUTPUT));
    (text, truncated || shortened)
}
pub(super) async fn run(
    cmd: &Command,
    inputs: BTreeMap<String, String>,
    cancel: &Cancellation,
) -> Result<Effect, Error> {
    let copy = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .prefix("ls-verify-")
        .tempdir_in("/tmp")
        .map_err(|_| Error::Io)?;
    for (name, text) in inputs {
        let path = copy.path().join(name);
        fs::create_dir_all(path.parent().ok_or(Error::Denied)?).map_err(|_| Error::Io)?;
        fs::write(&path, text).map_err(|_| Error::Io)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o400)).map_err(|_| Error::Io)?;
    }
    // Fixed launcher. The shell never parses argv as source. Prefix on stderr
    // distinguishes a setup failure from a test exiting with status 1.
    const READY: &[u8] = b"verification-ready\n";
    let mut process = Process::new("/usr/bin/bwrap");
    process
        .env_clear()
        .env("PATH", "/usr/bin")
        .env("LANG", "C.UTF-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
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
        .arg(copy.path())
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
            r#"printf 'verification-ready\n' >&2; exec "$@""#,
            "verify",
        ])
        .args(&cmd.argv);
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    let mut child = process.spawn().map_err(|_| Error::Isolation)?;
    let out = child.stdout.take().ok_or(Error::Isolation)?;
    let err = child.stderr.take().ok_or(Error::Isolation)?;
    let wait = async {
        let state = tokio::select! {biased;
            s=child.wait()=>return s.map(|s|if s.success(){Status::Passed}else{Status::Failed}).map_err(|_|Error::Unknown),
            _=cancel.cancelled()=>Status::Cancelled,
            _=tokio::time::sleep(cmd.timeout)=>Status::Timeout,
        };
        child.kill().await.map_err(|_| Error::Unknown)?;
        Ok(state)
    };
    let stderr = async {
        let mut err = err;
        let mut head = [0; READY.len()];
        let ready = err.read_exact(&mut head).await.is_ok() && head == READY;
        (ready, collect(err).await)
    };
    let (status, out, (ready, err)) = tokio::join!(wait, collect(out), stderr);
    let status = status?;
    if !ready && matches!(status, Status::Failed | Status::Passed) {
        return Err(Error::Isolation);
    }
    let (out, stdout_truncated) = decode(out?);
    let (err, stderr_truncated) = decode(err?);
    Ok(Effect::Checked {
        status,
        stdout: out,
        stderr: err,
        stdout_truncated,
        stderr_truncated,
    })
}
