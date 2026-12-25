use loushang::hosting::*;
use std::time::Duration;

fn fixture() -> Workspace {
    Workspace::memory(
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
    let verified = w
        .execute(w.plan(Operation::Check).unwrap(), &token)
        .await
        .unwrap();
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
        Workspace::memory(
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
    let w = Workspace::memory(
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
