use loushang::hosting::{
    Cancellation, Command, Effect, Error, Grant, Operation, Plan, Workspace,
    discovery::{Discovery, Query},
    edit::Replacement,
    git::{Attribution, GitSnapshot, Staged, Working},
};
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    time::Duration,
};
use tempfile::{TempDir, tempdir};

const FILE: &str = "src/order.rs";
fn fixture(text: &str) -> TempDir {
    let t = tempdir().unwrap();
    fs::create_dir(t.path().join("src")).unwrap();
    fs::write(t.path().join(FILE), text).unwrap();
    fs::write(t.path().join("draft"), "user draft").unwrap();
    t
}
fn open(root: &Path) -> Workspace {
    open_grants(
        root,
        vec![
            Grant {
                path: FILE.into(),
                writable: true,
            },
            Grant {
                path: "draft".into(),
                writable: false,
            },
        ],
    )
}
fn open_grants(root: &Path, g: Vec<Grant>) -> Workspace {
    Workspace::open(
        root,
        g,
        Command {
            argv: vec!["/usr/bin/cmp".into(), FILE.into(), "draft".into()],
            timeout: Duration::from_secs(2),
        },
    )
    .unwrap()
}
fn replace<'a>(byte: usize, expected: &'a str, text: &'a str) -> Replacement<'a> {
    Replacement {
        byte,
        expected,
        text,
    }
}
fn deny<T>(actual: Result<T, Error>, expected: Error) {
    assert_eq!(actual.err(), Some(expected))
}
fn sha(text: &str) -> String {
    format!("{:x}", Sha256::digest(text))
}
fn output(plan: &Plan) -> &str {
    let Operation::Write { path, text } = plan.operation() else {
        panic!("not a write")
    };
    assert_eq!(path, FILE);
    text
}
async fn publish(w: &mut Workspace, p: Plan, before: &str, after: &str) {
    assert_eq!(output(&p), after);
    let diff = p.preview().to_owned();
    assert_eq!(
        w.execute(p, &Cancellation::new()).await.unwrap(),
        Effect::Written {
            before: sha(before),
            after: sha(after),
            diff
        }
    );
    assert_eq!(w.read(FILE).unwrap(), after);
}

#[tokio::test]
async fn all_offsets_use_original_utf8_bytes_preserving_other_bytes() {
    let input = "\u{feff}价=10，税=10\r\n10\r\n尾";
    let result = "\u{feff}价=100，税=8\r\n10\r\n尾";
    let t = fixture(input);
    let mut w = open(t.path());
    let c = Cancellation::new();
    let source = w.edit_source(FILE, &c).unwrap();
    assert_eq!(source.path(), FILE);
    assert_eq!(source.text(), input);
    assert_eq!(source.fingerprint(), w.fingerprint().unwrap());
    let p = w
        .plan_edit(
            &source,
            &[replace(7, "10", "100"), replace(16, "10", "8")],
            &c,
        )
        .unwrap();
    assert_eq!(source.fingerprint(), p.fingerprint());
    let ordinary = w
        .plan(Operation::Write {
            path: FILE.into(),
            text: result.into(),
        })
        .unwrap();
    assert_eq!(p.version(), ordinary.version());
    assert_eq!(p.preview(), ordinary.preview());
    assert!(p.preview().contains("100"));
    assert!(!p.preview().contains('\r'));
    publish(&mut w, p, input, result).await;
    assert_eq!(fs::read(t.path().join(FILE)).unwrap(), result.as_bytes());
    deny(
        w.plan_edit(&source, &[replace(7, "10", "11")], &c),
        Error::Conflict,
    );
}

#[test]
fn original_anchor_required_no_search_and_no_partial_plan() {
    let t = fixture("温abcabc");
    let w = open(t.path());
    let c = Cancellation::new();
    let s = w.edit_source(FILE, &c).unwrap();
    for changes in [
        vec![],
        vec![replace(1, "abc", "X")],
        vec![replace(usize::MAX, "abc", "X")],
        vec![replace(3, "", "X")],
        vec![replace(3, "a", "a")],
        vec![replace(3, "a", "\0")],
        vec![replace(3, "\0", "x")],
        vec![replace(3, "abc", "X"), replace(4, "bc", "Y")],
        vec![replace(3, "ab", "X"), replace(3, "a", "Y")],
        vec![replace(6, "a", "X"), replace(3, "a", "Y")],
        vec![replace(3, "a", "ab"), replace(4, "bc", "c")],
    ] {
        deny(w.plan_edit(&s, &changes, &c), Error::Denied);
    }
    for changes in [
        vec![replace(4, "abc", "X")],
        vec![replace(9, "a", "X")],
        vec![replace(3, "abc", "X"), replace(6, "abc!", "Y")],
    ] {
        deny(w.plan_edit(&s, &changes, &c), Error::Conflict);
    }
    assert_eq!(w.fingerprint().unwrap(), s.fingerprint());
    assert_eq!(w.read(FILE).unwrap(), "温abcabc");
}

#[tokio::test]
async fn adjacent_deletions_anchored_insert_and_fill_existing_empty_file() {
    let t = fixture("abc");
    let mut w = open(t.path());
    let c = Cancellation::new();
    for (from, to, changes) in [
        (
            "abc",
            "b?",
            vec![
                replace(0, "a", ""),
                replace(1, "b", "b?"),
                replace(2, "c", ""),
            ],
        ),
        ("b?", "", vec![replace(0, "b?", "")]),
        ("", "🌲", vec![replace(0, "", "🌲")]),
    ] {
        let source = w.edit_source(FILE, &c).unwrap();
        if from.is_empty() {
            deny(
                w.plan_edit(&source, &[replace(0, "", "X"), replace(0, "", "Y")], &c),
                Error::Denied,
            );
        }
        let p = w.plan_edit(&source, &changes, &c).unwrap();
        publish(&mut w, p, from, to).await;
    }
}

#[tokio::test]
async fn authority_scopes_and_cancellation() {
    let t = fixture("x");
    let mut w = open(t.path());
    let mut same = open(t.path());
    let c = Cancellation::new();
    let stop = Cancellation::new();
    stop.cancel();
    for path in [
        "draft",
        "src/../draft",
        "src/new.rs",
        ".env",
        "src/./order.rs",
    ] {
        deny(w.edit_source(path, &c), Error::Denied);
        deny(w.edit_source(path, &stop), Error::Cancelled);
    }
    let s = w.edit_source(FILE, &c).unwrap();
    let changes = [replace(0, "x", "y")];
    assert_eq!(w.identity(), same.identity());
    deny(same.plan_edit(&s, &changes, &c), Error::Denied);
    deny(same.plan_edit(&s, &[], &stop), Error::Cancelled);
    deny(w.plan_edit(&s, &changes, &stop), Error::Cancelled);
    let p = w.plan_edit(&s, &changes, &c).unwrap();
    deny(same.execute(p, &c).await, Error::Conflict);
    let p = w.plan_edit(&s, &changes, &c).unwrap();
    deny(w.execute(p, &stop).await, Error::Cancelled);
    assert_eq!(w.fingerprint().unwrap(), s.fingerprint());
    assert!(!t.path().join("src/new.rs").exists());
}

#[test]
fn changed_target_or_other_input_before_proposal_never_rebases() {
    for change in ["target", "other", "replace", "mode", "hardlink", "symlink"] {
        let t = fixture("one\nlocal\n");
        let w = open(t.path());
        let c = Cancellation::new();
        let s = w.edit_source(FILE, &c).unwrap();
        let path = t.path().join(FILE);
        let other = t.path().join("draft");
        let mut expected = Error::Conflict;
        match change {
            "target" => fs::write(&path, "one\nnew user text\n").unwrap(),
            "other" => fs::write(other, "draft updated").unwrap(),
            "replace" => {
                let stage = t.path().join("stage");
                fs::write(&stage, s.text()).unwrap();
                fs::rename(stage, &path).unwrap();
            }
            "mode" => {
                let mut mode = fs::metadata(&path).unwrap().permissions();
                mode.set_mode(mode.mode() ^ 0o100);
                fs::set_permissions(&path, mode).unwrap();
            }
            "hardlink" => {
                fs::hard_link(&path, t.path().join("link")).unwrap();
                expected = Error::Denied;
            }
            "symlink" => {
                fs::remove_file(&path).unwrap();
                symlink(other, &path).unwrap();
                expected = Error::Denied;
            }
            _ => unreachable!(),
        }
        let current = fs::read(&path).unwrap();
        deny(w.plan_edit(&s, &[replace(0, "one", "two")], &c), expected);
        assert_eq!(fs::read(&path).unwrap(), current);
    }
}

#[tokio::test]
async fn changed_after_approval_and_other_writer_win() {
    for competing in [false, true] {
        let t = fixture("one\n");
        let mut w = open(t.path());
        let c = Cancellation::new();
        let s = w.edit_source(FILE, &c).unwrap();
        let ours = w.plan_edit(&s, &[replace(0, "one", "two")], &c).unwrap();
        if competing {
            let mut other = open(t.path());
            let foreign = other.edit_source(FILE, &c).unwrap();
            let p = other
                .plan_edit(&foreign, &[replace(0, "one", "peer")], &c)
                .unwrap();
            publish(&mut other, p, "one\n", "peer\n").await;
        } else {
            fs::write(t.path().join(FILE), "peer\n").unwrap();
        }
        deny(w.execute(ours, &c).await, Error::Conflict);
        assert_eq!(w.read(FILE).unwrap(), "peer\n");
    }
}

#[test]
fn count_and_byte_limits_before_diff() {
    let t = fixture(&"x".repeat(65));
    let w = open(t.path());
    let c = Cancellation::new();
    let s = w.edit_source(FILE, &c).unwrap();
    let items: Vec<_> = (0..65).map(|pos| replace(pos, "x", "Z")).collect();
    assert_eq!(
        output(&w.plan_edit(&s, &items[..64], &c).unwrap()),
        "Z".repeat(64) + "x"
    );
    deny(w.plan_edit(&s, &items, &c), Error::Limit);
    let long = "x".repeat(256 * 1024);
    deny(
        w.plan_edit(&s, &[replace(0, &long, "y"), replace(1, "x", "z")], &c),
        Error::Limit,
    );
    deny(
        w.plan_edit(&s, &[replace(0, "x", &long), replace(1, "x", "z")], &c),
        Error::Limit,
    );
    deny(w.plan_edit(&s, &[replace(0, "x", &long)], &c), Error::Limit);
    assert_eq!(
        output(&w.plan_edit(&s, &[replace(0, s.text(), &long)], &c).unwrap()),
        long
    );
}

#[test]
fn full_workspace_budget_is_still_shared() {
    let t = fixture("x");
    let root = t.path();
    let c = Cancellation::new();
    let mut grants = vec![Grant {
        path: FILE.into(),
        writable: true,
    }];
    let full = "a".repeat(256 * 1024);
    for i in 0..16 {
        let name = format!("aux{i}");
        fs::write(root.join(&name), if i == 15 { &full[1..] } else { &full }).unwrap();
        grants.push(Grant {
            path: name,
            writable: false,
        });
    }
    let w = open_grants(root, grants);
    let s = w.edit_source(FILE, &c).unwrap();
    assert_eq!(
        output(&w.plan_edit(&s, &[replace(0, "x", "y")], &c).unwrap()),
        "y"
    );
    deny(w.plan_edit(&s, &[replace(0, "x", "xy")], &c), Error::Limit);
}

fn git(root: &Path, args: &[&str]) -> Vec<u8> {
    let out = std::process::Command::new("/usr/bin/git")
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ])
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}");
    out.stdout
}

#[tokio::test]
async fn discover_review_edit_reconcile_and_separately_reverse_only_our_change() {
    let head = "fn price(x:u32)->u32 { x / 10 }\n";
    let t = fixture(head);
    let root = t.path();
    git(
        root,
        &[
            "init",
            "-q",
            "--template=",
            "--object-format=sha1",
            "--initial-branch=main",
        ],
    );
    git(root, &["add", FILE]);
    git(root, &["commit", "-qm", "initial"]);
    let staged = format!("// staged user note\n{head}");
    let local = format!("{staged}// 我的未暂存修改 x / 10\n");
    fs::write(root.join(FILE), &staged).unwrap();
    git(root, &["add", FILE]);
    fs::write(root.join(FILE), &local).unwrap();
    let index = fs::read(root.join(".git/index")).unwrap();
    let c = Cancellation::new();
    let d = Discovery::open(root, "src", &["rs"]).unwrap();
    let hits = d.inspect(Query::Literal("x / 10"), &c).unwrap();
    assert!(!hits.has_omissions());
    assert_eq!(hits.files().len(), 1);
    let found = &hits.files()[0];
    assert_eq!(found.locations().len(), 2);
    let byte = found.locations()[0].byte;
    assert_eq!(found.path(), FILE);
    // Separately select exact writable input, command and Git observation.
    let mut w = open(root);
    let base = GitSnapshot::capture(root, &w, &c).unwrap();
    let status = base.statuses().find(|row| row.path == FILE).unwrap();
    assert_eq!(
        (status.staged, status.working),
        (Staged::Modified, Working::Modified)
    );
    assert!(
        base.statuses()
            .any(|row| row.path == "draft" && row.working == Working::Untracked)
    );
    let source = w.edit_source(found.path(), &c).unwrap();
    assert_eq!(source.text(), d.read(found, &c).unwrap());
    assert_eq!(source.fingerprint(), base.workspace_fingerprint());
    assert_eq!(status.digest, sha(source.text()));
    let denied = w
        .plan_edit(&source, &[replace(byte, "x / 10", "x / 5")], &c)
        .unwrap();
    let rejected = denied.version().to_owned();
    drop(denied);
    assert_eq!(w.fingerprint().unwrap(), source.fingerprint());
    assert_eq!(fs::read(root.join(".git/index")).unwrap(), index);
    let approved = w
        .plan_edit(&source, &[replace(byte, "x / 10", "x.div_ceil(10)")], &c)
        .unwrap();
    assert_ne!(approved.version(), rejected);
    assert_eq!(approved.fingerprint(), base.workspace_fingerprint());
    let next = local.replacen("x / 10", "x.div_ceil(10)", 1);
    publish(&mut w, approved, &local, &next).await;
    let after = GitSnapshot::capture(root, &w, &c).unwrap();
    let diff = base.compare(&after).unwrap();
    assert!(!diff.head_changed && !diff.index_bytes_changed);
    assert!(diff.paths.iter().any(|p| p.path == FILE
        && !p.staged_entry_changed
        && p.working_entry_changed
        && p.attribution == Attribution::MatchesWrite));
    assert_eq!(git(root, &["show", ":src/order.rs"]), staged.as_bytes());
    assert_eq!(git(root, &["show", "HEAD:src/order.rs"]), head.as_bytes());
    assert_eq!(fs::read(root.join("draft")).unwrap(), b"user draft");
    // A second explicit approval is required, even to reverse one exact edit.
    let current = w.edit_source(FILE, &c).unwrap();
    assert_eq!(current.fingerprint(), after.workspace_fingerprint());
    assert_eq!(current.text(), next);
    // Neither sampling nor abandoning a proposal may erase the last receipt.
    let abandoned = w
        .plan_edit(&current, &[replace(byte, "x.div_ceil(10)", "x / 20")], &c)
        .unwrap();
    drop(abandoned);
    let observed = GitSnapshot::capture(root, &w, &c).unwrap();
    assert_eq!(
        observed.workspace_fingerprint(),
        after.workspace_fingerprint()
    );
    assert_eq!(base.compare(&observed).unwrap(), diff);
    let reverse = w
        .plan_edit(&current, &[replace(byte, "x.div_ceil(10)", "x / 10")], &c)
        .unwrap();
    assert_eq!(output(&reverse), source.text());
    publish(&mut w, reverse, &next, &local).await;
    let end = GitSnapshot::capture(root, &w, &c).unwrap();
    assert_eq!(end.commit(), base.commit());
    assert!(base.statuses().eq(end.statuses()));
    assert_eq!(fs::read(root.join(".git/index")).unwrap(), index);
    assert_eq!(fs::read(root.join("draft")).unwrap(), b"user draft");
}

#[test]
fn stale_discovery_cannot_stand_in_for_new_source() {
    let t = fixture("fee = 10\n");
    let root = t.path();
    let c = Cancellation::new();
    let d = Discovery::open(root, "src", &["rs"]).unwrap();
    let report = d.inspect(Query::Literal("10"), &c).unwrap();
    let hit = &report.files()[0];
    fs::write(root.join(FILE), "tax = 10\nuser note\n").unwrap();
    let w = open(root);
    let fresh = w.edit_source(hit.path(), &c).unwrap();
    // Same bytes at the same position, but the trusted host must stop.
    assert!(fresh.text()[hit.locations()[0].byte..].starts_with("10"));
    deny(d.read(hit, &c), Error::Conflict);
    assert_eq!(w.read(FILE).unwrap(), "tax = 10\nuser note\n");
}
#[tokio::test]
async fn reverse_is_a_separate_proposal_and_never_overwrites_a_later_edit() {
    let t = fixture("user\nvalue = 3\n");
    let root = t.path();
    let mut w = open(root);
    let c = Cancellation::new();
    let s = w.edit_source(FILE, &c).unwrap();
    let plan = w.plan_edit(&s, &[replace(13, "3", "4")], &c).unwrap();
    let stale = w.plan_edit(&s, &[replace(13, "3", "4")], &c).unwrap();
    publish(&mut w, plan, s.text(), "user\nvalue = 4\n").await;
    deny(w.execute(stale, &c).await, Error::Conflict);
    let fresh = w.edit_source(FILE, &c).unwrap();
    let reverse = w.plan_edit(&fresh, &[replace(13, "4", "3")], &c).unwrap();
    fs::write(root.join(FILE), "new user change\nvalue = 4\n").unwrap();
    deny(w.execute(reverse, &c).await, Error::Conflict);
    assert_eq!(w.read(FILE).unwrap(), "new user change\nvalue = 4\n");
}

#[test]
fn approval_depending_on_index_requires_a_separate_git_recheck() {
    let t = fixture("one");
    let root = t.path();
    let c = Cancellation::new();
    git(
        root,
        &[
            "init",
            "-q",
            "--template=",
            "--object-format=sha1",
            "--initial-branch=main",
        ],
    );
    git(root, &["add", FILE]);
    git(root, &["commit", "-qm", "initial"]);
    fs::write(root.join(FILE), "two").unwrap();
    let w = open(root);
    let before = GitSnapshot::capture(root, &w, &c).unwrap();
    let s = w.edit_source(FILE, &c).unwrap();
    let plan = w.plan_edit(&s, &[replace(0, "two", "three")], &c).unwrap();
    git(root, &["add", FILE]);
    let after = GitSnapshot::capture(root, &w, &c).unwrap();
    let diff = before.compare(&after).unwrap();
    assert!(diff.index_bytes_changed);
    assert!(
        diff.paths
            .iter()
            .any(|p| p.path == FILE && p.staged_entry_changed && !p.working_entry_changed)
    );
    assert_eq!(plan.fingerprint(), after.workspace_fingerprint());
    drop(plan);
    assert_eq!(w.read(FILE).unwrap(), "two");
    assert_eq!(git(root, &["show", ":src/order.rs"]), b"two");
}
#[test]
fn max_size_is_checked_on_the_final_result_not_an_intermediate_state() {
    let input = "a".repeat(256 * 1024);
    let t = fixture(&input);
    let w = open(t.path());
    let c = Cancellation::new();
    let s = w.edit_source(FILE, &c).unwrap();
    let p = w
        .plan_edit(&s, &[replace(0, "a", "bc"), replace(1, "a", "")], &c)
        .unwrap();
    assert_eq!(output(&p), format!("bc{}", &input[2..]));
    let p = w.plan_edit(&s, &[replace(0, &input, "")], &c).unwrap();
    assert_eq!(output(&p), "");
}
#[test]
fn identical_output_shares_a_version_without_proving_authorization() {
    let t = fixture("a\nb\n");
    let w = open(t.path());
    let c = Cancellation::new();
    let s = w.edit_source(FILE, &c).unwrap();
    let p = w
        .plan_edit(&s, &[replace(0, "a", "c"), replace(2, "b", "d")], &c)
        .unwrap();
    let other = w.plan_edit(&s, &[replace(0, "a\nb", "c\nd")], &c).unwrap();
    assert_eq!(p.version(), other.version());
    assert_eq!(p.operation(), other.operation());
    let escaped = w
        .plan_edit(&s, &[replace(2, "b", "\x1b[31m\u{202E}x")], &c)
        .unwrap();
    assert!(!escaped.preview().contains(['\x1b', '\u{202E}']));
    assert_eq!(output(&escaped), "a\n\x1b[31m\u{202E}x\n");
    assert_eq!(w.read(FILE).unwrap(), s.text());
}
