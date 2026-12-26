use loushang::hosting::{
    Cancellation, Command, Effect, Error, Grant, Operation, Workspace,
    git::{Attribution::*, GitSnapshot, InspectError, Staged, Working},
};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    time::Duration,
};

fn git(root: &Path, args: &[&str]) -> String {
    let output = std::process::Command::new("/usr/bin/git")
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_OPTIONAL_LOCKS", "0")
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
    assert!(output.status.success(), "{:?}", output.stderr);
    String::from_utf8(output.stdout).unwrap()
}
fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    git(
        r,
        &[
            "init",
            "-q",
            "--template=",
            "--initial-branch=main",
            "--object-format=sha1",
        ],
    );
    fs::create_dir(r.join("src")).unwrap();
    fs::write(r.join("src/file"), "base\n").unwrap();
    fs::write(r.join("rules"), "expected\n").unwrap();
    fs::write(r.join("other"), "ungranted\n").unwrap();
    git(r, &["add", "src/file", "rules", "other"]);
    git(r, &["commit", "-qm", "initial"]);
    fs::write(r.join("src/file"), "base\nstaged\n").unwrap();
    git(r, &["add", "src/file"]);
    fs::write(r.join("src/file"), "base\nstaged\nlocal\n").unwrap();
    fs::write(r.join("scratch"), "untracked\n").unwrap();
    dir
}
fn open(root: &Path, write: bool) -> Workspace {
    with_command(root, write, "/usr/bin/true")
}
fn with_command(root: &Path, write: bool, command: &str) -> Workspace {
    Workspace::open(
        root,
        ["src/file", "rules", "scratch"]
            .map(|path| Grant {
                path: path.into(),
                writable: write && path == "src/file",
            })
            .to_vec(),
        Command {
            argv: vec![command.into()],
            timeout: Duration::from_secs(1),
        },
    )
    .unwrap()
}
fn capture(root: &Path, w: &Workspace) -> GitSnapshot {
    GitSnapshot::capture(root, w, &Cancellation::new()).unwrap()
}
fn edit(text: &str) -> Operation {
    Operation::Write {
        path: "src/file".into(),
        text: text.into(),
    }
}
async fn write(w: &mut Workspace, text: &str) -> String {
    let plan = w.plan(edit(text)).unwrap();
    let Effect::Written { after, .. } = w.execute(plan, &Cancellation::new()).await.unwrap() else {
        panic!()
    };
    after
}

#[test]
fn raw_layers_match_git_and_observation_never_refreshes_index_or_widens_grants() {
    let dir = fixture();
    let r = dir.path();
    let w = open(r, false);
    let bytes = || {
        [
            ".git/index",
            ".git/HEAD",
            "src/file",
            "rules",
            "scratch",
            "other",
        ]
        .map(|name| fs::read(r.join(name)).unwrap())
    };
    let before = bytes();
    let snapshot = capture(r, &w);
    assert_eq!(snapshot.commit(), git(r, &["rev-parse", "HEAD"]).trim());
    assert_eq!(snapshot.workspace_fingerprint(), w.fingerprint().unwrap());
    assert_eq!(
        snapshot
            .statuses()
            .map(|s| (s.path.as_str(), s.staged, s.working))
            .collect::<Vec<_>>(),
        [
            ("rules", Staged::Clean, Working::Clean),
            ("scratch", Staged::Clean, Working::Untracked),
            ("src/file", Staged::Modified, Working::Modified)
        ]
    );
    assert_eq!(
        git(r, &["status", "--porcelain=v1", "--no-renames"]),
        "MM src/file\n?? scratch\n"
    );
    assert_eq!(git(r, &["show", ":src/file"]), "base\nstaged\n");
    assert_eq!(w.read("other"), Err(Error::Denied));
    assert_eq!(w.read(".git/index"), Err(Error::Denied));
    assert_eq!(w.plan(edit("no")).unwrap_err(), Error::Denied);
    assert_eq!(bytes(), before);
}

#[tokio::test]
async fn same_file_preserves_dirty_layers_and_later_peer_cannot_claim_receipt() {
    let dir = fixture();
    let r = dir.path();
    let mut a = open(r, true);
    let mut b = open(r, true);
    let before = capture(r, &a);
    let original = fs::read(r.join(".git/index")).unwrap();
    let approved = "base\nstaged\nlocal\nfix\n";
    let digest = write(&mut a, approved).await;
    let current = capture(r, &a);
    let diff = before.compare(&current).unwrap();
    assert!(!diff.head_changed && !diff.index_bytes_changed);
    assert_eq!(diff.paths.len(), 3);
    let ours = &diff.paths[2];
    assert!(ours.working_entry_changed && !ours.staged_entry_changed && !ours.head_entry_changed);
    assert_eq!(ours.attribution, MatchesWrite);
    assert_eq!(current.statuses().last().unwrap().digest, digest);
    assert_eq!(witness(&before, r, &b), Unattributed);
    assert_eq!(fs::read_to_string(r.join("src/file")).unwrap(), approved);
    assert_eq!(git(r, &["show", ":src/file"]), "base\nstaged\n");
    assert_eq!(
        fs::read_to_string(r.join("scratch")).unwrap(),
        "untracked\n"
    );
    assert_eq!(fs::read(r.join(".git/index")).unwrap(), original);
    let peer_before = capture(r, &b);
    write(&mut b, approved).await;
    assert_eq!(witness(&before, r, &a), Superseded);
    assert_eq!(witness(&peer_before, r, &b), MatchesWrite);
    assert_eq!(witness(&before, r, &b), Unattributed);
    write(&mut b, "peer\n").await;
    assert_eq!(witness(&before, r, &a), Superseded);
    assert_eq!(a.read("src/file").unwrap(), "peer\n");
}
fn witness(
    before: &GitSnapshot,
    root: &Path,
    w: &Workspace,
) -> loushang::hosting::git::Attribution {
    before.compare(&capture(root, w)).unwrap().paths[2].attribution
}

#[tokio::test]
async fn peer_writing_the_proposed_bytes_is_not_our_success() {
    let dir = fixture();
    let r = dir.path();
    let mut a = open(r, true);
    let mut b = open(r, true);
    let before = capture(r, &a);
    let proposal = a.plan(edit("desired")).unwrap();
    write(&mut b, "desired").await;
    assert_eq!(witness(&before, r, &a), Unattributed);
    assert_eq!(
        a.execute(proposal, &Cancellation::new()).await,
        Err(Error::Conflict)
    );
    assert_eq!(witness(&before, r, &a), Unattributed);
    assert_eq!(a.read("src/file").unwrap(), "desired");
}

#[test]
fn detects_index_only_worktree_only_and_head_only_changes() {
    let dir = fixture();
    let r = dir.path();
    let w = open(r, false);
    let initial = capture(r, &w);
    git(r, &["add", "scratch"]);
    let staged = capture(r, &w);
    let a = initial.compare(&staged).unwrap();
    assert!(a.index_bytes_changed && !a.head_changed);
    assert!(a.paths[1].staged_entry_changed && !a.paths[1].working_entry_changed);
    assert_eq!(staged.statuses().nth(1).unwrap().staged, Staged::Added);
    git(r, &["commit", "-qm", "staged"]);
    let committed = capture(r, &w);
    let b = staged.compare(&committed).unwrap();
    assert!(b.head_changed && b.paths[1].head_entry_changed && !b.paths[1].staged_entry_changed);
    assert_eq!(committed.statuses().nth(1).unwrap().staged, Staged::Clean);
    git(r, &["rm", "--cached", "-q", "scratch"]);
    let deleted = capture(r, &w);
    let row = deleted.statuses().nth(1).unwrap();
    assert_eq!(
        (row.staged, row.working),
        (Staged::Deleted, Working::Untracked)
    );
    fs::write(r.join("scratch"), "still not tracked\n").unwrap();
    fs::write(r.join("src/file"), "still dirty\n").unwrap();
    fs::set_permissions(r.join("rules"), fs::Permissions::from_mode(0o755)).unwrap();
    let changed = capture(r, &w);
    let c = deleted.compare(&changed).unwrap();
    assert!(!c.head_changed && !c.index_bytes_changed);
    assert!(
        c.paths
            .iter()
            .all(|p| p.working_entry_changed && p.attribution == Unattributed)
    );
    assert_eq!(
        changed.statuses().next().unwrap().working,
        Working::Modified
    );
}

#[test]
fn cancelled_locked_or_damaged_metadata_is_never_reported_as_clean() {
    let dir = fixture();
    let r = dir.path();
    let w = open(r, false);
    let token = Cancellation::new();
    token.cancel();
    assert!(matches!(
        GitSnapshot::capture(r, &w, &token),
        Err(InspectError::Workspace(Error::Cancelled))
    ));
    fs::write(r.join(".git/index.lock"), "").unwrap();
    let observe = || GitSnapshot::capture(r, &w, &Cancellation::new());
    assert!(matches!(observe(), Err(InspectError::Changed)));
    fs::remove_file(r.join(".git/index.lock")).unwrap();
    fs::write(r.join(".git/index"), "secret-marker").unwrap();
    let err = observe().err().unwrap();
    assert_eq!(err, InspectError::Invalid);
    assert!(!err.to_string().contains("secret-marker"));
    fs::write(r.join(".git/index"), vec![1; 1024 * 1024 + 1]).unwrap();
    assert!(matches!(
        observe(),
        Err(InspectError::Workspace(Error::Limit))
    ));
}

#[test]
fn explicit_roots_scopes_and_git_directory_identity_must_match() {
    let a = fixture();
    let b = fixture();
    let r = a.path();
    let w = open(r, false);
    assert!(matches!(
        GitSnapshot::capture(b.path(), &w, &Cancellation::new()),
        Err(InspectError::DifferentScope)
    ));
    let base = capture(r, &w);
    for other in [
        capture(b.path(), &open(b.path(), false)),
        capture(r, &open(r, true)),
    ] {
        assert_eq!(base.compare(&other), Err(InspectError::DifferentScope));
    }
    fs::rename(r.join(".git"), r.join("saved")).unwrap();
    symlink("saved", r.join(".git")).unwrap();
    assert!(matches!(
        GitSnapshot::capture(r, &w, &Cancellation::new()),
        Err(InspectError::Workspace(Error::Denied))
    ));
    fs::remove_file(r.join(".git")).unwrap();
    fs::rename(b.path().join(".git"), r.join(".git")).unwrap();
    assert_eq!(
        base.compare(&capture(r, &w)),
        Err(InspectError::DifferentScope)
    );
}

#[test]
fn local_scripts_and_ungranted_paths_are_not_part_of_capture() {
    let dir = fixture();
    let r = dir.path();
    let w = open(r, false);
    let original = capture(r, &w);
    fs::write(r.join("other"), "outside").unwrap();
    fs::write(r.join(".gitattributes"), "* filter=trap diff=trap\n").unwrap();
    let trap = r.join("trap");
    fs::write(&trap, "#!/bin/sh\ntouch ran\nexit 1\n").unwrap();
    fs::set_permissions(&trap, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(r.join(".git/config"),"[core]\n fsmonitor = ./trap\n[filter \"trap\"]\n clean = ./trap\n[diff \"trap\"]\n command = ./trap\n").unwrap();
    let next = capture(r, &w);
    assert!(!r.join("ran").exists());
    assert_eq!(next.statuses().count(), 3);
    assert!(
        original
            .compare(&next)
            .unwrap()
            .paths
            .iter()
            .all(|p| !p.working_entry_changed)
    );
}

#[test]
fn unsupported_index_and_unsafe_refs_are_not_an_empty_repository() {
    let dir = fixture();
    let r = dir.path();
    let w = open(r, false);
    let observe = || GitSnapshot::capture(r, &w, &Cancellation::new());
    git(r, &["update-index", "--index-version=4"]);
    assert!(matches!(observe(), Err(InspectError::Unsupported)));
    fs::write(r.join(".git/HEAD"), "ref: refs/heads/../../elsewhere\n").unwrap();
    assert!(matches!(observe(), Err(InspectError::Unsupported)));
    fs::write(r.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    let refs = r.join(".git/refs");
    fs::rename(&refs, r.join("real")).unwrap();
    symlink(r.join("real"), &refs).unwrap();
    assert!(matches!(
        observe(),
        Err(InspectError::Workspace(Error::Denied))
    ));
}

#[tokio::test]
async fn subsequent_failed_attempt_and_peer_inputs_do_not_extend_attribution() {
    let dir = fixture();
    let r = dir.path();
    let mut w = open(r, true);
    let before = capture(r, &w);
    write(&mut w, "local fix").await;
    fs::write(r.join("scratch"), "outside").unwrap();
    let report = before.compare(&capture(r, &w)).unwrap();
    assert_eq!(report.paths[2].attribution, MatchesWrite);
    assert_eq!(report.paths[1].attribution, Unattributed);
    assert!(report.paths[1].working_entry_changed);
    let token = Cancellation::new();
    token.cancel();
    let next = w.plan(edit("later")).unwrap();
    assert_eq!(w.execute(next, &token).await, Err(Error::Cancelled));
    assert_eq!(witness(&before, r, &w), Unattributed);
    assert_eq!(w.read("src/file").unwrap(), "local fix");
}

#[test]
fn a_second_staged_edit_and_an_out_of_scope_index_change_remain_distinct() {
    let dir = fixture();
    let r = dir.path();
    let w = open(r, false);
    let first = capture(r, &w);
    git(r, &["add", "src/file"]);
    fs::write(r.join("src/file"), "next unstaged version\n").unwrap();
    let second = capture(r, &w);
    for observed in [&first, &second] {
        let file = observed.statuses().last().unwrap();
        assert_eq!(
            (file.staged, file.working),
            (Staged::Modified, Working::Modified)
        );
    }
    let changed = first.compare(&second).unwrap();
    assert!(changed.paths[2].staged_entry_changed && changed.paths[2].working_entry_changed);
    assert_eq!(changed.paths[2].attribution, Unattributed);
    fs::write(r.join("other"), "ungranted edit\n").unwrap();
    git(r, &["add", "other"]);
    let third = capture(r, &w);
    let outside = second.compare(&third).unwrap();
    assert!(outside.index_bytes_changed && !outside.head_changed);
    assert!(outside.paths.iter().all(|item| item.path != "other"
        && !item.staged_entry_changed
        && !item.working_entry_changed
        && !item.head_entry_changed));
}

#[test]
fn lock_name_is_never_an_authoritative_branch() {
    let dir = fixture();
    let r = dir.path();
    let w = open(r, false);
    let head = r.join(".git/refs/heads/main");
    fs::copy(&head, head.with_extension("lock")).unwrap();
    fs::write(r.join(".git/HEAD"), "ref: refs/heads/main.lock\n").unwrap();
    assert!(matches!(
        GitSnapshot::capture(r, &w, &Cancellation::new()),
        Err(InspectError::Unsupported)
    ));
}

#[test]
fn reject_illegal_names_before_touching_any_ref_component() {
    let dir = fixture();
    let r = dir.path();
    let w = open(r, false);
    let head = r.join(".git/HEAD");
    let refuse = |branch: &str| {
        fs::write(&head, format!("ref: refs/heads/{branch}\n")).unwrap();
        assert_eq!(
            GitSnapshot::capture(r, &w, &Cancellation::new()).err(),
            Some(InspectError::Unsupported),
            "{branch}"
        );
    };
    refuse("main.lock"); // absent
    fs::write(r.join(".git/refs/heads/main.lock"), "invalid\n").unwrap();
    refuse("main.lock"); // present but not an object
    fs::write(&head, "ref: refs/heads/main\n").unwrap();
    assert_eq!(
        capture(r, &w).commit(),
        git(r, &["rev-parse", "HEAD"]).trim()
    );
    for name in [
        "main..test",
        "main.",
        "nested.lock/topic",
        "topic/end.lock",
        "topic/.dot",
        "topic//file",
    ] {
        let path = r.join(".git/refs/heads").join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::copy(r.join(".git/refs/heads/main"), path).unwrap();
        refuse(name); // valid commit bytes
    }
    // Even trying to open refs now would return Denied, not Unsupported.
    fs::rename(r.join(".git/refs"), r.join("somewhere")).unwrap();
    symlink(r.join("somewhere"), r.join(".git/refs")).unwrap();
    for name in [
        "main.lock",
        "main.LOCK",
        "team.lock/branch",
        "v1..2",
        "name.",
        "team./branch",
        "team/.private",
        ".foo",
        "a/../b",
        "a//b",
        "a/",
        "/a",
        "a b",
        "x@y",
        "a~b",
        "a?b",
        "a:b",
        "a^b",
        "a*b",
        "a[b",
        "a\\b",
        "a\0b",
        "-first",
        "HEAD",
        "",
    ] {
        refuse(name);
    }
    refuse(&"a".repeat(129));
    refuse(
        &[
            "a".repeat(125),
            "b".repeat(125),
            "c".repeat(125),
            "d".repeat(124),
        ]
        .join("/"),
    );
}

#[test]
fn nested_branch_at_supported_limit_and_detached_head_on_same_commit() {
    let dir = fixture();
    let r = dir.path();
    let w = open(r, false);
    let initial = capture(r, &w);
    let long = [
        "a".repeat(128),
        "b".repeat(128),
        "c".repeat(128),
        "d".repeat(114),
    ]
    .join("/");
    assert_eq!(long.len(), 501);
    for branch in ["team/v2.1+hot_fix-3", "fix.locked", &long] {
        git(r, &["branch", branch, initial.commit()]);
        git(
            r,
            &["symbolic-ref", "HEAD", &format!("refs/heads/{branch}")],
        );
        let next = capture(r, &w);
        let diff = initial.compare(&next).unwrap();
        assert!(diff.head_changed && !diff.index_bytes_changed);
        assert_eq!(initial.commit(), next.commit());
        assert!(
            diff.paths.iter().all(|p| !p.head_entry_changed
                && !p.working_entry_changed
                && !p.staged_entry_changed)
        );
    }
    fs::write(r.join(".git/HEAD"), format!("{}\n", initial.commit())).unwrap();
    let detached = capture(r, &w);
    assert_eq!(detached.commit(), git(r, &["rev-parse", "HEAD"]).trim());
    let diff = initial.compare(&detached).unwrap();
    assert!(diff.head_changed && !diff.index_bytes_changed);
    assert!(
        diff.paths
            .iter()
            .all(|p| !p.head_entry_changed && !p.working_entry_changed && !p.staged_entry_changed)
    );
}

#[test]
fn noncanonical_names_and_zero_ids_do_not_disappear() {
    use sha1::{Digest, Sha1};
    let dir = fixture();
    let r = dir.path();
    let w = open(r, false);
    let reject = || {
        assert_eq!(
            GitSnapshot::capture(r, &w, &Cancellation::new()).err(),
            Some(InspectError::Invalid)
        )
    };
    let index = r.join(".git/index");
    let bytes = fs::read(&index).unwrap();
    for name in [true, false] {
        let mut body = bytes[..bytes.len() - 20].to_vec();
        if name {
            assert_eq!(&body[74..79], b"other");
            body[74..79].copy_from_slice(b"../er");
        } else {
            body[52..72].fill(0);
        }
        body.extend_from_slice(&Sha1::digest(&body));
        fs::write(&index, &body).unwrap();
        reject();
    }
    fs::write(index, bytes).unwrap();
    let commit = git(r, &["cat-file", "commit", "HEAD"]);
    let (_, tail) = commit.split_once('\n').unwrap();
    for (name, n) in [("", 1), ("..", 1), ("a/b", 1), (".git", 1), ("other", 0)] {
        let mut tree = format!("100644 {name}\0").into_bytes();
        tree.extend_from_slice(&[n; 20]);
        let tree = object(r, "tree", &tree);
        let id = object(r, "commit", format!("tree {tree}\n{tail}").as_bytes());
        fs::write(r.join(".git/HEAD"), format!("{id}\n")).unwrap();
        reject();
    }
}

#[tokio::test]
async fn sequential_receipts_busy_and_abandoned_write() {
    let dir = fixture();
    let r = dir.path();
    // A check can be accepted before launch fails. The uncollected result
    // must still fence new writes, and its failure cannot erase a receipt.
    let missing = "/usr/bin/loushang-host03-nonexistent";
    assert!(!Path::new(missing).exists());
    let mut w = with_command(r, true, missing);
    let token = Cancellation::new();
    let before = capture(r, &w);
    write(&mut w, "first").await;
    let first = capture(r, &w);
    assert_eq!(
        before.compare(&first).unwrap().paths[2].attribution,
        MatchesWrite
    );
    write(&mut w, "second").await;
    assert_eq!(witness(&before, r, &w), Unattributed);
    assert_eq!(witness(&first, r, &w), MatchesWrite);
    let plan = w.plan(Operation::Check).unwrap();
    let handle = w.start_check(plan, &token).unwrap();
    let next = w.plan(edit("third")).unwrap();
    assert_eq!(w.execute(next, &token).await, Err(Error::Busy));
    assert_eq!(witness(&first, r, &w), MatchesWrite);
    assert_eq!(w.finish_check(&handle).await, Err(Error::Isolation));
    assert!(w.pending_check().is_none());
    assert_eq!(witness(&first, r, &w), MatchesWrite);
    let plan = w.plan(edit("dropped")).unwrap();
    {
        let wait = w.execute(plan, &token);
        tokio::pin!(wait);
        tokio::select! {biased;
            result=&mut wait=>panic!("expected pre-commit pause {result:?}"),
            _=std::future::ready(())=>{}
        }
    }
    assert_eq!(witness(&first, r, &w), Unattributed);
    assert_eq!(w.read("src/file").unwrap(), "second");
}

#[test]
fn many_authorized_entries_must_share_one_real_tree_scan_budget() {
    let dir = fixture();
    let r = dir.path();
    for n in 0..1200 {
        fs::write(r.join(format!("{}-{n}", "x".repeat(215))), "").unwrap();
    }
    let grants: Vec<_> = (0..64)
        .map(|n| {
            let path = format!("file-{n}");
            fs::write(r.join(&path), "").unwrap();
            Grant {
                path,
                writable: false,
            }
        })
        .collect();
    git(r, &["add", "."]);
    git(r, &["commit", "-qm", "large root"]);
    let size = git(r, &["cat-file", "-s", "HEAD^{tree}"])
        .trim()
        .parse::<usize>()
        .unwrap();
    assert!(size < 1024 * 1024 && size * 64 > 16 * 1024 * 1024);
    let read = |files| {
        let w = Workspace::open(
            r,
            files,
            Command {
                argv: vec!["/usr/bin/true".into()],
                timeout: Duration::from_secs(1),
            },
        )
        .unwrap();
        GitSnapshot::capture(r, &w, &Cancellation::new())
    };
    assert_eq!(read(grants[..1].to_vec()).unwrap().statuses().count(), 1);
    assert_eq!(
        read(grants).err(),
        Some(InspectError::Workspace(Error::Limit))
    );
}

#[test]
fn redirecting_metadata_to_identical_copies_is_denied() {
    let dir = fixture();
    let r = dir.path();
    let w = open(r, false);
    let first = capture(r, &w);
    let id = first.commit();
    for name in [
        "HEAD",
        "index",
        "refs/heads/main",
        &format!("objects/{}/{}", &id[..2], &id[2..]),
    ] {
        let metadata = r.join(".git").join(name);
        let saved = r.join("saved");
        fs::rename(&metadata, &saved).unwrap();
        symlink(&saved, &metadata).unwrap();
        assert_eq!(
            GitSnapshot::capture(r, &w, &Cancellation::new()).err(),
            Some(InspectError::Workspace(Error::Denied))
        );
        fs::remove_file(&metadata).unwrap();
        fs::rename(&saved, &metadata).unwrap();
    }
    assert_eq!(capture(r, &w).commit(), id);
}

fn object(r: &Path, kind: &str, bytes: &[u8]) -> String {
    use sha1::{Digest, Sha1};
    use std::io::Write;
    let mut data = format!("{kind} {}\0", bytes.len()).into_bytes();
    data.extend_from_slice(bytes);
    let name = format!("{:x}", Sha1::digest(&data));
    let path = r.join(".git/objects").join(&name[..2]).join(&name[2..]);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    enc.write_all(&data).unwrap();
    fs::write(path, enc.finish().unwrap()).unwrap();
    name
}

#[test]
fn invalid_metadata_cannot_mask_a_change_as_an_absent_entry() {
    use sha1::{Digest, Sha1};
    let dir = fixture();
    let r = dir.path();
    // Git sorts "src" as "src/" when it is a tree.
    for name in ["src-", "src.", "src0"] {
        fs::write(r.join(name), name).unwrap();
    }
    git(r, &["add", "src-", "src.", "src0"]);
    git(r, &["commit", "-qm", "tree order"]);
    let w = open(r, false);
    let initial = capture(r, &w);
    let reject = || {
        assert_eq!(
            GitSnapshot::capture(r, &w, &Cancellation::new()).err(),
            Some(InspectError::Invalid)
        )
    };
    let index = r.join(".git/index");
    let original = fs::read(&index).unwrap();
    let mut body = original[..original.len() - 20].to_vec();
    // Replace "rules" with "src", without disturbing entry order, size,
    // alignment or checksum. src- and src. separate src and src/file.
    let pos = body.windows(6).position(|part| part == b"rules\0").unwrap();
    assert_eq!(&body[pos - 2..pos], &[0, 5]);
    body[pos - 1] = 3;
    body[pos..pos + 5].copy_from_slice(b"src\0\0");
    body.extend_from_slice(&Sha1::digest(&body));
    fs::write(&index, body).unwrap();
    reject();
    fs::write(index, original).unwrap();

    let commit = git(r, &["cat-file", "commit", "HEAD"]);
    let (first, tail) = commit.split_once('\n').unwrap();
    let point_to = |message: &str| {
        let id = object(r, "commit", message.as_bytes());
        fs::write(r.join(".git/HEAD"), format!("{id}\n")).unwrap();
    };
    for broken in [
        first.to_string(),
        format!("{first}{tail}"),
        format!("{first}\n{first}\n{tail}"),
    ] {
        point_to(&broken);
        reject();
    }
    for names in [["z", "a"], ["a", "a"]] {
        let mut tree = Vec::new();
        for name in names {
            tree.extend(format!("100644 {name}\0").as_bytes());
            tree.extend([1; 20]);
        }
        let id = object(r, "tree", &tree);
        point_to(&format!("tree {id}\n{tail}"));
        reject();
    }
    fs::write(r.join(".git/HEAD"), format!("{}\n", initial.commit())).unwrap();
    assert_eq!(capture(r, &w).commit(), initial.commit());
}

#[tokio::test]
async fn verified_real_check_does_not_replace_the_write_witness() {
    let dir = fixture();
    let r = dir.path();
    let mut w = open(r, true);
    let token = Cancellation::new();
    let before = capture(r, &w);
    write(&mut w, "sample\n").await;
    let after = capture(r, &w);
    assert_eq!(witness(&before, r, &w), MatchesWrite);
    let plan = w.plan(Operation::Check).unwrap();
    let check = w.start_check(plan, &token).unwrap();
    let blocked = w.plan(edit("cannot run")).unwrap();
    assert_eq!(w.execute(blocked, &token).await, Err(Error::Busy));
    assert_eq!(witness(&before, r, &w), MatchesWrite);
    assert!(matches!(
        w.finish_check(&check).await.unwrap(),
        Effect::Checked {
            status: loushang::hosting::Status::Passed,
            ..
        }
    ));
    assert!(w.pending_check().is_none());
    assert_eq!(witness(&before, r, &w), MatchesWrite);
    assert_eq!(witness(&after, r, &w), Unattributed);
    assert_eq!(w.read("src/file").unwrap(), "sample\n");
}

#[test]
fn observations_hold_no_descriptors_even_when_the_reader_exits_early() {
    const ENV: &str = "LOUSHANG_HOST03_READER_CHILD";
    if std::env::var_os(ENV).is_some() {
        let r = std::env::current_dir().unwrap();
        let w = open(&r, false);
        let _obs = capture(&r, &w);
        std::process::exit(43);
    }
    let dir = fixture();
    let r = dir.path();
    let count = || {
        fs::read_dir("/proc/self/fd")
            .unwrap()
            .flatten()
            .filter_map(|item| fs::read_link(item.path()).ok())
            .filter(|path| path.starts_with(r))
            .count()
    };
    let w = open(r, false);
    assert_eq!(count(), 1);
    let before = capture(r, &w);
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "observations_hold_no_descriptors_even_when_the_reader_exits_early",
        ])
        .env(ENV, "1")
        .current_dir(r)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(43));
    for _ in 0..8 {
        assert_eq!(capture(r, &w).commit(), before.commit());
        let lock = r.join(".git/index.lock");
        fs::write(&lock, "").unwrap();
        assert_eq!(
            GitSnapshot::capture(r, &w, &Cancellation::new()).err(),
            Some(InspectError::Changed)
        );
        fs::remove_file(lock).unwrap();
        assert_eq!(count(), 1);
    }
    drop(w);
    assert_eq!(count(), 0);
    assert_eq!(before.statuses().count(), 3);
}

#[test]
fn second_symbolic_hop_is_unsupported_even_when_git_can_resolve_it() {
    let dir = fixture();
    let r = dir.path();
    let w = open(r, false);
    let expected = capture(r, &w).commit().to_owned();
    git(r, &["symbolic-ref", "refs/heads/alias", "refs/heads/main"]);
    git(r, &["symbolic-ref", "HEAD", "refs/heads/alias"]);
    assert_eq!(
        fs::read(r.join(".git/HEAD")).unwrap(),
        b"ref: refs/heads/alias\n"
    );
    assert_eq!(
        fs::read(r.join(".git/refs/heads/alias")).unwrap(),
        b"ref: refs/heads/main\n"
    );
    assert_eq!(git(r, &["rev-parse", "HEAD"]).trim(), expected);
    let observe = || GitSnapshot::capture(r, &w, &Cancellation::new()).err();
    let main = r.join(".git/refs/heads/main");
    let saved = r.join(".git/refs/heads/saved");
    let valid = observe();
    fs::rename(&main, &saved).unwrap();
    let missing = observe();
    symlink(&saved, &main).unwrap();
    let linked = observe();
    assert_eq!(
        [valid, missing, linked],
        [Some(InspectError::Unsupported); 3]
    );
    fs::remove_file(&main).unwrap();
    fs::rename(&saved, &main).unwrap();
    fs::write(r.join(".git/refs/heads/alias"), format!("{expected}\n")).unwrap();
    assert_eq!(capture(r, &w).commit(), expected);
}

#[test]
fn broken_reference_records_are_not_unsupported_aliases() {
    let dir = fixture();
    let r = dir.path();
    let w = open(r, false);
    let head = r.join(".git/HEAD");
    let branch = r.join(".git/refs/heads/main");
    let id = capture(r, &w).commit().to_owned();
    let observe = || GitSnapshot::capture(r, &w, &Cancellation::new()).err();
    for record in [
        id.as_bytes(),
        b"not-a-commit\n",
        b"0000000000000000000000000000000000000000\n",
        b"ref: refs/heads/main",
        b"ref: refs/heads/main\nsecond\n",
        b"ref: refs/heads/main\r\n",
        b"ref: refs/heads/\xff\n",
        b"ref: \n",
        b"\n",
    ] {
        fs::write(&head, record).unwrap();
        assert_eq!(observe(), Some(InspectError::Invalid), "direct {record:?}");
        fs::write(&head, b"ref: refs/heads/main\n").unwrap();
        fs::write(&branch, record).unwrap();
        assert_eq!(observe(), Some(InspectError::Invalid), "branch {record:?}");
    }
    fs::write(&branch, format!("{id}\n")).unwrap();
    assert_eq!(capture(r, &w).commit(), id);
    fs::write(&head, b"ref: refs/tags/v1\n").unwrap();
    assert_eq!(observe(), Some(InspectError::Unsupported));
}

#[test]
fn packed_only_refs_and_objects_have_no_implicit_fallback() {
    let dir = fixture();
    let r = dir.path();
    let w = open(r, false);
    let before = capture(r, &w);
    let commit = before.commit();
    git(r, &["pack-refs", "--all"]);
    assert!(!r.join(".git/refs/heads/main").exists());
    assert_eq!(git(r, &["rev-parse", "HEAD"]).trim(), commit);
    let observe = || GitSnapshot::capture(r, &w, &Cancellation::new()).err();
    assert_eq!(observe(), Some(InspectError::Workspace(Error::Denied)));
    fs::write(r.join(".git/HEAD"), format!("{commit}\n")).unwrap();
    assert_eq!(capture(r, &w).commit(), commit);
    git(r, &["repack", "-a"]);
    let loose = r.join(".git/objects").join(&commit[..2]).join(&commit[2..]);
    let saved = r.join("saved-commit");
    fs::rename(&loose, &saved).unwrap();
    assert_eq!(git(r, &["cat-file", "-t", "HEAD"]).trim(), "commit");
    assert_eq!(observe(), Some(InspectError::Workspace(Error::Denied)));
    fs::rename(&saved, &loose).unwrap();
    assert_eq!(capture(r, &w).commit(), commit);
}
