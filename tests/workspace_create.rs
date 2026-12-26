use loushang::hosting::{
    Cancellation, Command, Error as W, Grant, Operation, Workspace,
    create::{Error, Presence, Target},
    git::{GitSnapshot, InspectError, Staged, Working},
};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    os::unix::fs::{MetadataExt, symlink},
    path::Path,
    sync::{Arc, Barrier},
    time::Duration,
};
use tempfile::{TempDir, tempdir};
const NAME: &str = "tests/price.rs";
fn git(root: &Path, args: &[&str]) -> Vec<u8> {
    let output = std::process::Command::new("/usr/bin/git")
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{args:?}");
    output.stdout
}
fn fixture() -> TempDir {
    let t = tempdir().unwrap();
    let r = t.path();
    fs::create_dir(r.join("tests")).unwrap();
    fs::write(r.join("price.rs"), "base").unwrap();
    fs::write(r.join("tests/old.rs"), "old").unwrap();
    fs::write(r.join("draft"), "private").unwrap();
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
    git(r, &["add", "price.rs", "tests/old.rs"]);
    git(r, &["commit", "-qm", "base"]);
    t
}
fn workspace(r: &Path, names: &[&str]) -> Workspace {
    Workspace::open(
        r,
        names
            .iter()
            .map(|n| Grant {
                path: n.to_string(),
                writable: false,
            })
            .collect(),
        Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: Duration::from_secs(1),
        },
    )
    .unwrap()
}
fn open(r: &Path) -> Workspace {
    workspace(r, &["price.rs", "draft"])
}
fn deny<T>(result: Result<T, Error>, w: W) {
    assert_eq!(result.err(), Some(Error::Workspace(w)))
}
fn target(t: &TempDir, w: &Workspace, c: &Cancellation) -> Target {
    Target::open(t.path(), w, NAME, c).unwrap()
}

#[test]
fn exact_new_file_rejection_and_separate_readmission_in_dirty_repository() {
    let t = fixture();
    let r = t.path();
    fs::write(r.join("price.rs"), "staged").unwrap();
    git(r, &["add", "price.rs"]);
    fs::write(r.join("price.rs"), "staged + local").unwrap();
    let index = fs::read(r.join(".git/index")).unwrap();
    let c = Cancellation::new();
    let mut w = open(r);
    let before = GitSnapshot::capture(r, &w, &c).unwrap();
    let mut a = target(&t, &w, &c);
    assert_eq!(a.path(), NAME);
    assert_eq!(a.fingerprint(), before.workspace_fingerprint());
    assert_eq!(a.observe(&w, &c).unwrap(), Presence::Absent);
    let rejected = a.plan(&w, "wrong", &c).unwrap();
    let old = rejected.version().to_string();
    drop(rejected);
    assert!(!r.join(NAME).exists());
    let text = "\u{feff}价格\r\n\n\\end\x1b\u{202e}";
    let plan = a.plan(&w, text, &c).unwrap();
    assert_eq!(plan.path(), NAME);
    assert_eq!(plan.text(), text);
    assert_eq!(plan.fingerprint(), a.fingerprint());
    assert_ne!(old, plan.version());
    let version = plan.version().to_string();
    let diff = plan.preview().to_string();
    let digest = format!("{:x}", Sha256::digest(text));
    for part in [
        "0600",
        "此前缺席",
        "末尾无 LF",
        "--- /dev/null\n+++ b/tests/price.rs\n",
        "+\\u{feff}价格\\u{d}\n+\n+\\\\end\\u{1b}\\u{202e}\n",
        &digest,
        &format!("{} 字节", text.len()),
    ] {
        assert!(diff.contains(part), "{diff:?}");
    }
    assert!(!diff.contains(['\x1b', '\r', '\u{202e}']));
    assert!(
        w.plan(Operation::Write {
            path: NAME.into(),
            text: text.into()
        })
        .is_err()
    );
    let receipt = a.execute(&mut w, plan, &c).unwrap();
    assert_eq!(receipt.path(), NAME);
    assert_eq!(receipt.version(), version);
    assert_eq!(receipt.digest(), digest);
    assert_eq!(receipt.diff(), diff);
    assert_eq!(fs::read(r.join(NAME)).unwrap(), text.as_bytes());
    let m = fs::metadata(r.join(NAME)).unwrap();
    assert_eq!((m.nlink(), m.mode() & 0o7777), (1, 0o600));
    assert_eq!(a.observe(&w, &c).unwrap(), Presence::MatchesCreation);
    assert_eq!(w.read(NAME), Err(W::Denied));
    assert!(!w.writable(NAME));
    assert_eq!(w.files().collect::<Vec<_>>(), ["draft", "price.rs"]);
    assert_eq!(w.fingerprint().unwrap(), a.fingerprint());
    assert_eq!(fs::read(r.join(".git/index")).unwrap(), index);
    assert_eq!(git(r, &["show", "HEAD:price.rs"]), b"base");
    assert_eq!(git(r, &["show", ":price.rs"]), b"staged");
    assert_eq!(w.read("price.rs").unwrap(), "staged + local");
    assert_eq!(w.read("draft").unwrap(), "private");
    let after = GitSnapshot::capture(r, &w, &c).unwrap();
    let d = before.compare(&after).unwrap();
    assert!(!d.head_changed && !d.index_bytes_changed);
    assert!(d.paths.iter().all(|p| !p.working_entry_changed));
    let next = workspace(r, &[NAME]);
    let verified = GitSnapshot::capture(r, &next, &c).unwrap();
    let row = verified.statuses().next().unwrap();
    assert_eq!(
        (row.staged, row.working),
        (Staged::Clean, Working::Untracked)
    );
    assert_eq!(row.digest, digest);
    assert_eq!(next.read(NAME).unwrap(), text);
}

#[test]
fn empty_file_is_distinct_from_absence_and_creation_never_replays() {
    let t = fixture();
    let c = Cancellation::new();
    let mut w = open(t.path());
    let mut a = target(&t, &w, &c);
    let empty = a.plan(&w, "", &c).unwrap();
    let again = a.plan(&w, "", &c).unwrap();
    assert!(empty.preview().contains("空文件"));
    let receipt = a.execute(&mut w, empty, &c).unwrap();
    assert_eq!(receipt.digest(), format!("{:x}", Sha256::digest(b"")));
    assert!(t.path().join(NAME).is_file());
    deny(Target::open(t.path(), &w, NAME, &c), W::Conflict);
    fs::remove_file(t.path().join(NAME)).unwrap();
    assert_eq!(a.observe(&w, &c).unwrap(), Presence::Absent);
    deny(a.execute(&mut w, again, &c), W::Conflict);
    deny(a.plan(&w, "", &c), W::Conflict);
    assert!(!t.path().join(NAME).exists());
}

#[test]
fn tracked_deletions_and_index_only_additions_do_not_become_new_files() {
    let t = fixture();
    let r = t.path();
    let c = Cancellation::new();
    let w = open(r);
    let old = "tests/old.rs";
    fs::remove_file(r.join(old)).unwrap();
    deny(Target::open(r, &w, old, &c), W::Conflict);
    git(r, &["add", "-u", old]);
    deny(Target::open(r, &w, old, &c), W::Conflict);
    fs::write(r.join(NAME), "user").unwrap();
    git(r, &["add", NAME]);
    fs::remove_file(r.join(NAME)).unwrap();
    deny(Target::open(r, &w, NAME, &c), W::Conflict);
    assert_eq!(git(r, &["show", ":tests/price.rs"]), b"user");
    assert!(!r.join(old).exists() && !r.join(NAME).exists());
}
#[test]
fn rejected_path_prefixes_include_tracked_subtrees_and_index_only_prefixes() {
    let t = fixture();
    let r = t.path();
    let c = Cancellation::new();
    let w = open(r);
    fs::rename(r.join("tests"), r.join("moved")).unwrap();
    deny(Target::open(r, &w, "tests", &c), W::Conflict);
    git(r, &["add", "-u", "tests"]);
    assert_eq!(
        Target::open(r, &w, "tests", &c).err(),
        Some(Error::Git(InspectError::Unsupported))
    );
    fs::create_dir_all(r.join("tests/old.rs")).unwrap();
    assert_eq!(
        Target::open(r, &w, "tests/old.rs/child", &c).err(),
        Some(Error::Git(InspectError::Unsupported))
    );
    fs::write(r.join("staged"), "staged").unwrap();
    git(r, &["add", "staged"]);
    fs::remove_file(r.join("staged")).unwrap();
    fs::create_dir(r.join("staged")).unwrap();
    deny(Target::open(r, &w, "staged/sub", &c), W::Conflict);
    fs::write(r.join("moved/item"), "mine").unwrap();
    git(r, &["add", "moved/item"]);
    fs::rename(r.join("moved"), r.join("other")).unwrap();
    deny(Target::open(r, &w, "moved", &c), W::Conflict);
}
#[test]
fn changes_to_head_index_and_locks_stop_publication() {
    let t = fixture();
    let r = t.path();
    let c = Cancellation::new();
    let mut w = open(r);
    git(r, &["branch", "other"]);
    for i in 0..3 {
        let mut a = target(&t, &w, &c);
        let p = a.plan(&w, "test", &c).unwrap();
        match i {
            0 => {
                git(r, &["symbolic-ref", "HEAD", "refs/heads/other"]);
            }
            1 => {
                git(r, &["add", "draft"]);
            }
            _ => fs::write(r.join(".git/index.lock"), "").unwrap(),
        }
        let result = a.execute(&mut w, p, &c);
        if i == 2 {
            assert_eq!(result.err(), Some(Error::Git(InspectError::Changed)));
        } else {
            deny(result, W::Conflict)
        }
        assert_eq!(a.observe(&w, &c).unwrap(), Presence::Absent);
    }
    assert_eq!(git(r, &["show", ":draft"]), b"private");
}
#[test]
fn no_access_from_writable_list_reject_special_or_alias_paths() {
    let t = fixture();
    let r = t.path();
    let c = Cancellation::new();
    let w = open(r);
    symlink("tests", r.join("alias")).unwrap();
    fs::create_dir(r.join("Node_Modules")).unwrap();
    fs::create_dir(r.join("nested")).unwrap();
    fs::write(r.join("nested/.git"), "opaque").unwrap();
    for name in [
        "",
        "/abs",
        "../x",
        "a//b",
        "tests/./x",
        "-flag",
        "tests/key.PEM",
        ".git/config",
        "price.rs",
        "tests/credentials",
        "alias/file",
        "nested/file",
        "Node_Modules/file",
        "missing/file",
    ] {
        deny(Target::open(r, &w, name, &c), W::Denied);
    }
    deny(Target::open(r.join("tests"), &w, NAME, &c), W::Denied);
    assert!(!r.join("missing").exists());
    assert!(w.read(NAME).is_err());
    let other = tempdir().unwrap();
    fs::write(other.path().join("price.rs"), "same").unwrap();
    let w2 = workspace(other.path(), &["price.rs"]);
    assert!(Target::open(other.path(), &w2, "x", &c).is_err());
}
#[test]
fn occupied_names_never_follow_links_or_overwrite_even_empty_files() {
    for i in 0..5 {
        let t = fixture();
        let r = t.path();
        let c = Cancellation::new();
        let mut w = open(r);
        let mut a = target(&t, &w, &c);
        let p = a.plan(&w, "replacement", &c).unwrap();
        let dest = r.join(NAME);
        match i {
            0 => fs::write(&dest, "").unwrap(),
            1 => symlink("../draft", &dest).unwrap(),
            2 => symlink("missing", &dest).unwrap(),
            3 => fs::create_dir(&dest).unwrap(),
            _ => fs::hard_link(r.join("tests/old.rs"), &dest).unwrap(),
        }
        let before = fs::symlink_metadata(&dest).unwrap();
        deny(a.execute(&mut w, p, &c), W::Conflict);
        assert_eq!(a.observe(&w, &c).unwrap(), Presence::Occupied);
        assert!(Target::open(r, &w, NAME, &c).is_err());
        assert_eq!(fs::symlink_metadata(&dest).unwrap().ino(), before.ino());
        assert_eq!(fs::read(r.join("draft")).unwrap(), b"private");
        assert_eq!(fs::read(r.join("tests/old.rs")).unwrap(), b"old");
        if i == 0 {
            assert_eq!(fs::read(&dest).unwrap(), b"");
        }
    }
}
#[test]
fn directory_replacement_alias_and_project_move_stop_old_approval() {
    let container = tempdir().unwrap();
    let fixture = fixture();
    let root = container.path().join("repo");
    fs::rename(fixture.path(), &root).unwrap();
    let c = Cancellation::new();
    let mut w = open(&root);
    let make = || Target::open(&root, &w, NAME, &c).unwrap();
    let mut a = make();
    let mut b = make();
    let mut d = make();
    let p = a.plan(&w, "x", &c).unwrap();
    let q = b.plan(&w, "x", &c).unwrap();
    let s = d.plan(&w, "x", &c).unwrap();
    fs::rename(root.join("tests"), root.join("old")).unwrap();
    fs::create_dir(root.join("tests")).unwrap();
    deny(a.execute(&mut w, p, &c), W::Conflict);
    deny(a.observe(&w, &c), W::Conflict);
    fs::remove_dir(root.join("tests")).unwrap();
    symlink("old", root.join("tests")).unwrap();
    deny(b.execute(&mut w, q, &c), W::Denied);
    let moved = container.path().join("moved");
    fs::rename(&root, &moved).unwrap();
    symlink(&moved, &root).unwrap();
    deny(d.execute(&mut w, s, &c), W::Denied);
    assert!(!moved.join("old/price.rs").exists());
}
#[test]
fn same_name_same_text_but_other_instance_or_authorization_is_not_approval() {
    let t = fixture();
    let r = t.path();
    let c = Cancellation::new();
    let mut w = open(r);
    let mut other = open(r);
    let mut a = target(&t, &w, &c);
    let mut b = target(&t, &w, &c);
    let p = a.plan(&w, "x", &c).unwrap();
    let q = b.plan(&w, "x", &c).unwrap();
    assert_ne!(p.version(), q.version());
    deny(a.plan(&other, "x", &c), W::Conflict);
    deny(a.observe(&other, &c), W::Conflict);
    deny(b.execute(&mut w, p, &c), W::Conflict);
    deny(a.execute(&mut other, q, &c), W::Conflict);
    assert!(!r.join(NAME).exists());
}
#[test]
fn revalidate_inputs_before_planning_and_after_approval_while_respecting_locks() {
    let t = fixture();
    let r = t.path();
    let c = Cancellation::new();
    let mut w = open(r);
    let mut a = target(&t, &w, &c);
    let p = a.plan(&w, "x", &c).unwrap();
    fs::write(r.join("draft"), "revised").unwrap();
    deny(a.plan(&w, "y", &c), W::Conflict);
    deny(a.execute(&mut w, p, &c), W::Conflict);
    let mut b = target(&t, &w, &c);
    let q = b.plan(&w, "x", &c).unwrap();
    let file = File::open(r.join("price.rs")).unwrap();
    file.try_lock().unwrap();
    deny(b.execute(&mut w, q, &c), W::Conflict);
    File::open(r.join("draft")).unwrap().try_lock().unwrap();
    assert_eq!(fs::read(r.join("draft")).unwrap(), b"revised");
    assert!(!r.join(NAME).exists());
}
#[test]
fn cancel_before_each_call_and_require_fresh_approval_after_cancel() {
    let t = fixture();
    let r = t.path();
    let c = Cancellation::new();
    let mut w = open(r);
    let stop = Cancellation::new();
    stop.cancel();
    deny(Target::open(r, &w, "../invalid", &stop), W::Cancelled);
    let mut a = target(&t, &w, &c);
    let p = a.plan(&w, "test", &c).unwrap();
    deny(a.observe(&w, &stop), W::Cancelled);
    deny(a.plan(&w, "test", &stop), W::Cancelled);
    deny(a.execute(&mut w, p, &stop), W::Cancelled);
    deny(a.plan(&w, "test", &c), W::Conflict);
    assert_eq!(a.observe(&w, &c).unwrap(), Presence::Absent);
}
#[test]
fn same_bytes_in_new_object_or_modified_links_or_content_lose_the_witness() {
    for i in 0..3 {
        let t = fixture();
        let r = t.path();
        let c = Cancellation::new();
        let mut w = open(r);
        let mut a = target(&t, &w, &c);
        let p = a.plan(&w, "same", &c).unwrap();
        let dest = r.join(NAME);
        a.execute(&mut w, p, &c).unwrap();
        assert_eq!(a.observe(&w, &c).unwrap(), Presence::MatchesCreation);
        File::open(&dest).unwrap().try_lock().unwrap();
        match i {
            0 => {
                fs::write(r.join("other"), "same").unwrap();
                fs::rename(r.join("other"), &dest).unwrap();
            }
            1 => fs::hard_link(&dest, r.join("copy")).unwrap(),
            _ => fs::write(&dest, "late").unwrap(),
        }
        assert_eq!(a.observe(&w, &c).unwrap(), Presence::Occupied);
        assert_eq!(
            fs::read(&dest).unwrap(),
            if i == 2 { b"late" } else { b"same" }
        );
    }
}
#[test]
fn simultaneous_sessions_have_exactly_one_winner() {
    let t = fixture();
    let r = t.path();
    let gate = Arc::new(Barrier::new(2));
    let handles = ["A", "B"].map(|text| {
        let mut w = open(r);
        let c = Cancellation::new();
        let mut a = target(&t, &w, &c);
        let p = a.plan(&w, text, &c).unwrap();
        let gate = gate.clone();
        std::thread::spawn(move || {
            gate.wait();
            let error = a.execute(&mut w, p, &c).err();
            (text, error, a, w, c)
        })
    });
    // A conflict can precede the other publisher's link. Observe the final
    // name only after both calls have returned, without serializing them.
    let settled = handles.map(|handle| handle.join().unwrap());
    let mut winners = 0;
    for (text, e, a, w, c) in settled {
        let presence = a.observe(&w, &c).unwrap();
        if let Some(e) = e {
            assert_eq!(e, Error::Workspace(W::Conflict));
            assert_eq!(presence, Presence::Occupied)
        } else {
            winners += 1;
            assert_eq!(fs::read_to_string(r.join(NAME)).unwrap(), text);
            assert_eq!(presence, Presence::MatchesCreation)
        }
    }
    assert_eq!(winners, 1);
}
#[test]
fn exact_bytes_counts_and_batch_limits() {
    let t = fixture();
    let r = t.path();
    let c = Cancellation::new();
    let w = open(r);
    let a = target(&t, &w, &c);
    let unit = "x".repeat(256 * 1024);
    deny(a.plan(&w, "a\0b", &c), W::Denied);
    deny(a.plan(&w, &format!("{unit}x"), &c), W::Limit);
    let p = a.plan(&w, &unit, &c).unwrap();
    assert_eq!(p.text(), unit);
    assert!(p.preview().ends_with(&format!("+{unit}\n")));
    let files = (0..64).map(|n| format!("input{n}")).collect::<Vec<_>>();
    for name in &files {
        fs::write(r.join(name), "").unwrap();
    }
    let names = files.iter().map(|s| s.as_str()).collect::<Vec<_>>();
    let full = workspace(r, &names);
    deny(Target::open(r, &full, NAME, &c), W::Limit);
    let allowed = workspace(r, &names[..63]);
    target(&t, &allowed, &c).plan(&allowed, "", &c).unwrap();
    for name in &files[..16] {
        fs::write(r.join(name), &unit).unwrap();
    }
    fs::write(r.join(&files[15]), &unit[..unit.len() - 1]).unwrap();
    let large = workspace(r, &names[..16]);
    let mut b = target(&t, &large, &c);
    deny(b.plan(&large, "é", &c), W::Limit);
    let accepted = b.plan(&large, "x", &c).unwrap();
    let mut large = large;
    b.execute(&mut large, accepted, &c).unwrap();
    assert_eq!(fs::read(r.join(NAME)).unwrap(), b"x");
}

#[test]
fn linux_case_and_ignore_are_explicit_host_decisions() {
    let t = fixture();
    let r = t.path();
    fs::write(r.join(".gitignore"), "tests/price.rs\n").unwrap();
    fs::write(r.join("tests/Price.rs"), "keep").unwrap();
    git(r, &["add", "tests/Price.rs", ".gitignore"]);
    git(r, &["commit", "-qm", "case"]);
    assert_eq!(git(r, &["check-ignore", NAME]), b"tests/price.rs\n");
    let c = Cancellation::new();
    let mut w = open(r);
    let mut a = target(&t, &w, &c);
    let p = a.plan(&w, "local only\n", &c).unwrap();
    assert!(p.preview().contains("末尾有 LF"));
    a.execute(&mut w, p, &c).unwrap();
    assert_eq!(fs::read(r.join("tests/Price.rs")).unwrap(), b"keep");
    assert_eq!(fs::read(r.join(NAME)).unwrap(), b"local only\n");
    assert_eq!(git(r, &["check-ignore", NAME]), b"tests/price.rs\n");
    let readmitted = workspace(r, &[NAME]);
    assert_eq!(
        GitSnapshot::capture(r, &readmitted, &c)
            .unwrap()
            .statuses()
            .next()
            .unwrap()
            .working,
        Working::Untracked
    );
}

#[test]
fn corrupted_git_refuses_to_pretend_path_is_free() {
    let t = fixture();
    let r = t.path();
    let c = Cancellation::new();
    let w = open(r);
    let mut bytes = fs::read(r.join(".git/index")).unwrap();
    bytes[0] ^= 1;
    fs::write(r.join(".git/index"), bytes).unwrap();
    assert_eq!(
        Target::open(r, &w, NAME, &c).err(),
        Some(Error::Git(InspectError::Invalid))
    );
    assert!(!r.join(NAME).exists());
}
