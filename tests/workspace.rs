use loushang::hosting::*;
use std::time::Duration;

use std::fs;
struct Fixture {
    work: Workspace,
    dir: tempfile::TempDir,
}
impl std::ops::Deref for Fixture {
    type Target = Workspace;
    fn deref(&self) -> &Workspace {
        &self.work
    }
}
impl std::ops::DerefMut for Fixture {
    fn deref_mut(&mut self) -> &mut Workspace {
        &mut self.work
    }
}
fn real(files: Vec<(Grant, String)>, command: Command) -> Result<Fixture, Error> {
    let dir = tempfile::tempdir().unwrap();
    let mut grants = vec![];
    for (g, s) in files {
        fs::write(dir.path().join(&g.path), s).unwrap();
        grants.push(g);
    }
    let work = Workspace::open(dir.path(), grants, command)?;
    Ok(Fixture { work, dir })
}
fn fixture() -> Fixture {
    real(
        vec![
            (
                Grant {
                    path: "source.txt".into(),
                    writable: true,
                },
                "-".into(),
            ),
            (
                Grant {
                    path: "expected.txt".into(),
                    writable: false,
                },
                "+".into(),
            ),
        ],
        Command {
            argv: vec![
                "/usr/bin/cmp".into(),
                "source.txt".into(),
                "expected.txt".into(),
            ],
            timeout: Duration::from_secs(5),
        },
    )
    .unwrap()
}
fn write(path: &str, text: &str) -> Operation {
    Operation::Write {
        path: path.into(),
        text: text.into(),
    }
}
#[tokio::test]
async fn only_selected_files_can_be_changed() {
    let mut w = fixture();
    assert_eq!(w.files().count(), 2);
    for p in ["../source.txt", "/etc/passwd", "unknown", ".env"] {
        assert_eq!(w.read(p), Err(Error::Denied));
        assert_eq!(w.plan(write(p, "oops")).unwrap_err(), Error::Denied);
    }
    assert_eq!(
        w.plan(write("expected.txt", "-")).unwrap_err(),
        Error::Denied
    );
    let p = w.plan(write("source.txt", "+")).unwrap();
    assert!(p.preview().contains("source.txt"));
    let token = Cancellation::new();
    token.cancel();
    assert_eq!(w.execute(p, &token).await, Err(Error::Cancelled));
    assert_eq!(w.read("source.txt").unwrap(), "-");
}

#[tokio::test]
async fn stale_plans_cannot_write_or_verify_changed_files() {
    let mut w = fixture();
    let token = Cancellation::new();
    let check = w.plan(Operation::Check).unwrap();
    assert!(check.preview().contains("expected.txt"));
    let old = w.plan(write("source.txt", "bad")).unwrap();
    let update = w.plan(write("source.txt", "+")).unwrap();
    assert_ne!(old.version(), update.version());
    let preview = update.preview().to_owned();
    let result = w.execute(update, &token).await.unwrap();
    assert!(matches!(result,Effect::Written{diff,..} if diff==preview));
    assert_eq!(w.execute(old, &token).await, Err(Error::Conflict));
    assert_eq!(w.execute(check, &token).await, Err(Error::Conflict));
    assert_eq!(w.read("source.txt").unwrap(), "+");
    let check = w.plan(Operation::Check).unwrap();
    let verified = w.execute(check, &token).await.unwrap();
    assert!(matches!(
        verified,
        Effect::Checked {
            status: Status::Passed,
            ..
        }
    ));
}

#[tokio::test]
async fn check_fails_before_the_edit_and_preview_exposes_limits() {
    let mut w = fixture();
    let check = w.plan(Operation::Check).unwrap();
    for s in [
        "source.txt",
        "expected.txt",
        "/usr/bin/cmp",
        "5s",
        "64 KiB",
        "无网络",
        "不回写",
    ] {
        assert!(check.preview().contains(s));
    }
    let effect = w.execute(check, &Cancellation::new()).await.unwrap();
    assert!(matches!(
        effect,
        Effect::Checked {
            status: Status::Failed,
            stdout_truncated: false,
            stderr_truncated: false,
            ..
        }
    ));
    let edit = w.plan(write("source.txt", "+")).unwrap();
    for s in ["--- a/source.txt", "+++ b/source.txt", "@@", "256 KiB"] {
        assert!(edit.preview().contains(s));
    }
    assert_eq!(
        w.plan(write("source.txt", &"s".repeat(256 * 1024 + 1)))
            .unwrap_err(),
        Error::Limit
    );
}

#[test]
fn duplicate_grants_and_excessive_limits_fail() {
    let sample = |name: &str, n: usize| {
        (
            Grant {
                path: name.into(),
                writable: false,
            },
            "x".repeat(n),
        )
    };
    let open = |files, sec| {
        real(
            files,
            Command {
                argv: vec!["/usr/bin/true".into()],
                timeout: Duration::from_secs(sec),
            },
        )
    };
    assert!(matches!(
        open(vec![sample("a", 1), sample("a", 2)], 1),
        Err(Error::Denied)
    ));
    assert!(matches!(open(vec![sample("a", 1)], 61), Err(Error::Limit)));
    assert!(matches!(
        open(vec![sample("a", 256 * 1024 + 1)], 1),
        Err(Error::Limit)
    ));
    assert!(matches!(
        open((0..65).map(|n| sample(&n.to_string(), 1)).collect(), 1),
        Err(Error::Limit)
    ));
    assert!(matches!(
        open(
            (0..17)
                .map(|n| sample(&n.to_string(), 256 * 1024))
                .collect(),
            1
        ),
        Err(Error::Limit)
    ));
}

#[tokio::test]
async fn same_content_in_another_workspace_does_not_authorize_a_write() {
    let w = fixture();
    let mut other = fixture();
    let plan = w.plan(write("source.txt", "\x1b[2J\r\u{202e}")).unwrap();
    assert!(!plan.preview().contains(['\x1b', '\r', '\u{202e}']));
    assert_eq!(
        other.execute(plan, &Cancellation::new()).await,
        Err(Error::Conflict)
    );
    assert_eq!(other.read("source.txt").unwrap(), "-");
}

#[test]
fn aggregate_size_also_limits_replacements() {
    let mut files: Vec<_> = (0..16)
        .map(|i| {
            (
                Grant {
                    path: format!("f{i}"),
                    writable: false,
                },
                "x".repeat(256 * 1024),
            )
        })
        .collect();
    files.push((
        Grant {
            path: "extra".into(),
            writable: true,
        },
        String::new(),
    ));
    let w = real(
        files,
        Command {
            argv: vec!["/usr/bin/cmp".into(), "f1".into(), "f2".into()],
            timeout: Duration::from_secs(1),
        },
    )
    .unwrap();
    assert_eq!(w.plan(write("extra", "x")).unwrap_err(), Error::Limit);
}

#[tokio::test]
async fn cancel_after_validation_leaves_file_untouched() {
    let mut w = fixture();
    let text = "\u{061c}\u{200e}\u{200f}\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}";
    let plan = w.plan(write("source.txt", text)).unwrap();
    for c in text.chars() {
        assert!(!plan.preview().contains(c));
    }
    let token = Cancellation::new();
    {
        let execution = w.execute(plan, &token);
        tokio::pin!(execution);
        tokio::select! {biased;
            _=&mut execution=>panic!("no precommit checkpoint"),
            _=std::future::ready(())=>token.cancel(),
        }
        assert_eq!(execution.await, Err(Error::Cancelled));
    }
    assert_eq!(w.read("source.txt").unwrap(), "-");
}

#[tokio::test]
async fn changed_content_and_links_cannot_replace_originals() {
    use std::os::unix::fs::symlink;
    let mut w = fixture();
    let root = w.dir.path().to_owned();
    let src = root.join("source.txt");
    let old = w.plan(write("source.txt", "oops")).unwrap();
    fs::write(&src, "external").unwrap();
    assert_eq!(
        w.execute(old, &Cancellation::new()).await,
        Err(Error::Conflict)
    );
    assert_eq!(w.read("source.txt").unwrap(), "external");
    fs::hard_link(&src, root.join("other")).unwrap();
    assert_eq!(w.read("source.txt"), Err(Error::Denied));
    fs::remove_file(&src).unwrap();
    symlink("other", src).unwrap();
    assert_eq!(w.read("source.txt"), Err(Error::Denied));
    assert_eq!(fs::read_to_string(root.join("other")).unwrap(), "external");
}
#[test]
fn rejects_untrusted_grants_and_directory_links() {
    let root = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(root.path(), root.path().join("alias")).unwrap();
    fs::write(root.path().join("x"), "x").unwrap();
    for name in [
        "alias/x",
        "../x",
        "./x",
        ".env",
        "a/../x",
        "credentials.json",
        "x.pem",
        "/etc/passwd",
        "x//x",
    ] {
        let result = Workspace::open(
            root.path(),
            vec![Grant {
                path: name.into(),
                writable: true,
            }],
            Command {
                argv: vec!["/usr/bin/true".into()],
                timeout: Duration::from_secs(1),
            },
        );
        assert!(matches!(result, Err(Error::Denied)));
    }
}
fn script(code: &str, timeout: Duration) -> Fixture {
    real(
        vec![(
            Grant {
                path: "check.py".into(),
                writable: false,
            },
            code.into(),
        )],
        Command {
            argv: vec![
                "/usr/bin/python3".into(),
                "-I".into(),
                "-B".into(),
                "check.py".into(),
            ],
            timeout,
        },
    )
    .unwrap()
}
#[tokio::test]
async fn isolate_files_network_environment_and_drain_both_outputs() {
    let mut w = script(
        r#"import os, pathlib, socket, sys, subprocess
assert not os.path.exists('/home') and not os.path.exists('/etc/passwd')
assert not os.path.exists('private') and sys.stdin.read() == ''
assert not any('KEY' in k or 'TOKEN' in k or 'PROXY' in k for k in os.environ)
assert subprocess.run(['/usr/bin/test','!','-w','check.py']).returncode == 0
assert os.statvfs('.').f_flag & os.ST_RDONLY
for name in ('check.py','newfile'):
    try:
        open(name, 'a').close()
        raise AssertionError('writable snapshot')
    except OSError as e:
        assert e.errno in (13,30), e
assert subprocess.run(['/usr/bin/test','!','-e','/root']).returncode == 0
assert socket.socket().connect_ex(('192.0.2.1', 80)) != 0
assert not any(row.split()[0] != 'Iface' for row in open('/proc/net/route'))
pathlib.Path('/tmp/cache').write_text('scratch')
pathlib.Path('/build/result').write_text('product')
print('a'*80000)
print('b'*90000,file=sys.stderr)"#,
        Duration::from_secs(5),
    );
    fs::write(w.dir.path().join("private"), "secret").unwrap();
    let plan = w.plan(Operation::Check).unwrap();
    let result = w.execute(plan, &Cancellation::new()).await.unwrap();
    let Effect::Checked {
        status,
        stdout,
        stderr,
        stdout_truncated,
        stderr_truncated,
    } = result
    else {
        panic!()
    };
    assert_eq!(
        status,
        Status::Passed,
        "{}",
        stderr.chars().take(500).collect::<String>()
    );
    assert_eq!((stdout.len(), stderr.len()), (65536, 65536));
    assert!(stdout_truncated && stderr_truncated);
}
#[tokio::test]
async fn timeout_and_cancellation_reap_children_holding_pipes() {
    for stop in [false, true] {
        let mut w = script(
            "import subprocess,time\nsubprocess.Popen(['/usr/bin/sleep','20'])\ntime.sleep(20)",
            Duration::from_secs(if stop { 10 } else { 1 }),
        );
        let t = Cancellation::new();
        if stop {
            let c = t.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(500)).await;
                c.cancel();
            });
        }
        let plan = w.plan(Operation::Check).unwrap();
        let effect = tokio::time::timeout(Duration::from_secs(4), w.execute(plan, &t))
            .await
            .unwrap()
            .unwrap();
        let Effect::Checked { status, .. } = effect else {
            panic!()
        };
        assert_eq!(
            status,
            if stop {
                Status::Cancelled
            } else {
                Status::Timeout
            }
        );
    }
}
#[tokio::test]
async fn long_diff_escapes_hidden_text_and_preserves_mode() {
    use std::os::unix::fs::PermissionsExt;
    let mut w = fixture();
    let p = w.dir.path().join("source.txt");
    fs::set_permissions(&p, fs::Permissions::from_mode(0o750)).unwrap();
    fs::write(&p, "old\n".repeat(20000)).unwrap();
    let text = "new\n".repeat(20000) + "last\u{feff}\u{200b}\u{2060}";
    let plan = w.plan(write("source.txt", &text)).unwrap();
    assert!(plan.preview().contains("+last\\u{feff}\\u{200b}\\u{2060}"));
    assert_eq!(plan.preview().matches("-old\n").count(), 20000);
    assert_eq!(plan.preview().matches("+new\n").count(), 20000);
    w.execute(plan, &Cancellation::new()).await.unwrap();
    assert_eq!(fs::metadata(p).unwrap().permissions().mode() & 0o777, 0o750);
    assert_eq!(w.read("source.txt").unwrap(), text);
}
#[tokio::test]
async fn invalid_utf8_and_normal_exit_with_child_keep_bounds() {
    let mut w = script(
        "import os,subprocess\nsubprocess.Popen(['/usr/bin/sleep','20'])\nos.write(1,bytes([255])*40000)",
        Duration::from_secs(5),
    );
    let plan = w.plan(Operation::Check).unwrap();
    let effect = tokio::time::timeout(
        Duration::from_secs(4),
        w.execute(plan, &Cancellation::new()),
    )
    .await
    .unwrap()
    .unwrap();
    let Effect::Checked {
        status,
        stdout,
        stdout_truncated,
        ..
    } = effect
    else {
        panic!()
    };
    assert_eq!(status, Status::Passed);
    assert!(stdout_truncated);
    assert!(stdout.len() <= 65536);
}

#[tokio::test]
async fn nonprinting_format_and_variation_characters_are_explicit() {
    let mut w = fixture();
    let text =
        "中文\u{180e}\u{206a}\u{206f}\u{fff9}\u{fffb}\u{e0001}\u{e007f}\u{fe0f}\u{e0100}\u{e01ef}";
    let plan = w.plan(write("source.txt", text)).unwrap();
    assert!(plan.preview().contains("+中文"));
    for ch in text.chars().skip(2) {
        assert!(
            plan.preview().contains(&ch.escape_unicode().to_string()),
            "{ch:?}"
        );
    }
    w.execute(plan, &Cancellation::new()).await.unwrap();
    assert_eq!(w.read("source.txt").unwrap(), text);
}

#[tokio::test]
async fn same_inputs_repeat_the_same_failure_until_an_approved_edit() {
    let mut w = fixture();
    let t = Cancellation::new();
    let before = w.fingerprint().unwrap();
    let old = w.plan(Operation::Check).unwrap();
    for _ in 0..2 {
        let p = w.plan(Operation::Check).unwrap();
        assert_eq!(p.version(), old.version());
        assert!(matches!(
            w.execute(p, &t).await.unwrap(),
            Effect::Checked {
                status: Status::Failed,
                ..
            }
        ));
        assert_eq!(before, w.fingerprint().unwrap());
    }
    let edit = w.plan(write("source.txt", "+")).unwrap();
    w.execute(edit, &t).await.unwrap();
    assert_ne!(before, w.fingerprint().unwrap());
    assert_eq!(w.execute(old, &t).await, Err(Error::Conflict));
    let new = w.plan(Operation::Check).unwrap();
    assert!(matches!(
        w.execute(new, &t).await.unwrap(),
        Effect::Checked {
            status: Status::Passed,
            ..
        }
    ));
}

#[tokio::test]
async fn write_limit_is_inclusive_in_utf8_bytes() {
    let mut w = fixture();
    let full = "é".repeat(128 * 1024);
    let plan = w.plan(write("source.txt", &full)).unwrap();
    w.execute(plan, &Cancellation::new()).await.unwrap();
    assert_eq!(
        w.plan(write("source.txt", &(full.clone() + "x")))
            .unwrap_err(),
        Error::Limit
    );
    assert_eq!(w.read("source.txt").unwrap(), full);
}

#[test]
fn identity_and_fingerprint_include_paths_grants_and_exact_command() {
    let dir = tempfile::tempdir().unwrap();
    for p in ["a", "b"] {
        fs::write(dir.path().join(p), "same").unwrap()
    }
    let bind = |name: &str, writable, cmd: &str, sec| {
        let w = Workspace::open(
            dir.path(),
            vec![Grant {
                path: name.into(),
                writable,
            }],
            Command {
                argv: vec!["/usr/bin/test".into(), cmd.into()],
                timeout: Duration::from_secs(sec),
            },
        )
        .unwrap();
        (w.identity().to_owned(), w.fingerprint().unwrap())
    };
    let base = bind("a", true, "-e", 5);
    assert_eq!(base, bind("a", true, "-e", 5));
    for alt in [
        bind("b", true, "-e", 5),
        bind("a", false, "-e", 5),
        bind("a", true, "-f", 5),
        bind("a", true, "-e", 6),
    ] {
        assert_ne!(base.0, alt.0);
        assert_ne!(base.1, alt.1);
    }
}
