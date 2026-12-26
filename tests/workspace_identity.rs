use loushang::hosting::*;
use std::{fs, os::unix::fs::symlink, path::Path, time::Duration};

fn files() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("src")).unwrap();
    for path in ["src/a", "src/b", "rules"] {
        fs::write(root.path().join(path), "before").unwrap();
    }
    root
}
fn config(root: &Path, names: &[&str], program: &str, seconds: u64) -> Workspace {
    let grants = names
        .iter()
        .map(|p| Grant {
            path: p.to_string(),
            writable: *p != "rules",
        })
        .collect();
    let command = Command {
        argv: vec![format!("/usr/bin/{program}")],
        timeout: Duration::from_secs(seconds),
    };
    Workspace::open(root, grants, command).unwrap()
}
fn open(root: &Path, names: &[&str]) -> Workspace {
    config(root, names, "true", 2)
}
fn write(w: &Workspace, path: &str, text: &str) -> Plan {
    w.plan(Operation::Write {
        path: path.into(),
        text: text.into(),
    })
    .unwrap()
}

#[tokio::test]
async fn same_configuration_is_not_the_same_approval() {
    let root = files();
    let r = root.path();
    let a = open(r, &["src/a", "rules"]);
    let mut b = open(&r.join("."), &["rules", "src/a"]);
    let plan = write(&a, "src/a", "edited");
    assert_eq!(a.identity(), b.identity());
    assert_eq!(plan.fingerprint(), b.fingerprint().unwrap());
    assert_ne!(plan.version(), write(&b, "src/a", "edited").version());
    assert_eq!(
        b.execute(plan, &Cancellation::new()).await,
        Err(Error::Conflict)
    );
    assert_eq!(fs::read_to_string(r.join("src/a")).unwrap(), "before");
    for other in [
        open(r, &["src/a"]),
        config(r, &["rules", "src/a"], "true", 3),
        config(r, &["rules", "src/a"], "false", 2),
    ] {
        assert_ne!(a.identity(), other.identity());
    }
    let readonly = Workspace::open(
        r,
        ["src/a", "rules"]
            .map(|s| Grant {
                path: s.into(),
                writable: false,
            })
            .to_vec(),
        Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: Duration::from_secs(2),
        },
    )
    .unwrap();
    assert_ne!(readonly.identity(), a.identity());
    let initial = a.fingerprint().unwrap();
    fs::write(r.join("rules"), "after").unwrap();
    let reopened = open(r, &["src/a", "rules"]);
    assert_eq!(a.identity(), reopened.identity());
    assert_ne!(initial, reopened.fingerprint().unwrap());
}

#[tokio::test]
async fn moved_root_and_replacement_cannot_redirect_a_plan() {
    let root = files();
    let here = root.path().join("src");
    let there = root.path().join("moved");
    let mut a = open(&here, &["a"]);
    let plan = write(&a, "a", "edited");
    fs::rename(&here, &there).unwrap();
    assert_ne!(a.identity(), open(&there, &["a"]).identity());
    assert_eq!(a.read("a"), Err(Error::Denied));
    symlink(&there, &here).unwrap();
    assert_eq!(a.fingerprint(), Err(Error::Denied));
    fs::remove_file(&here).unwrap();
    fs::create_dir(&here).unwrap();
    fs::write(here.join("a"), "before").unwrap();
    assert_ne!(a.identity(), open(&here, &["a"]).identity());
    assert_eq!(a.read("a"), Err(Error::Conflict));
    assert_eq!(a.plan(Operation::Check).unwrap_err(), Error::Conflict);
    assert_eq!(
        a.execute(plan, &Cancellation::new()).await,
        Err(Error::Conflict)
    );
    for dir in [here, there] {
        assert_eq!(fs::read_to_string(dir.join("a")).unwrap(), "before");
    }
}

// The first pre-commit suspension is the existing W01 cancellation point.
async fn pause<F: std::future::Future>(mut execution: std::pin::Pin<&mut F>) {
    tokio::select! {biased;
        _=&mut execution=>panic!("expected a pre-commit cancellation point"),
        _=std::future::ready(())=>{}
    }
}

#[tokio::test]
async fn competing_writes_conflict_across_reopens_and_nested_roots() {
    let root = files();
    let r = root.path();
    let mut first = open(r, &["src/a", "rules"]);
    let mut second = open(r, &["rules", "src/a"]);
    let mut nested = config(&r.join("src"), &["a"], "false", 5);
    let token = Cancellation::new();
    let plan = write(&first, "src/a", "first");
    let stale = write(&second, "src/a", "outdated");
    let pending = first.execute(plan, &token);
    tokio::pin!(pending);
    pause(pending.as_mut()).await;
    for (w, path) in [(&mut second, "src/a"), (&mut nested, "a")] {
        let next = write(w, path, "second");
        assert_eq!(w.execute(next, &token).await, Err(Error::Conflict));
        assert_eq!(w.read(path).unwrap(), "before");
    }
    assert!(matches!(pending.await, Ok(Effect::Written { .. })));
    assert_eq!(second.execute(stale, &token).await, Err(Error::Conflict));
    assert_eq!(fs::read_to_string(r.join("src/a")).unwrap(), "first");
    let new = write(&second, "src/a", "reviewed");
    second.execute(new, &token).await.unwrap();
    assert_eq!(nested.read("a").unwrap(), "reviewed");
}

#[tokio::test]
async fn input_conflicts_in_both_directions_but_shared_readers_can_progress() {
    let root = files();
    let r = root.path();
    let mut first = open(r, &["src/a", "rules"]);
    let mut dependent = open(r, &["src/b", "src/a"]);
    let mut other = open(r, &["src/b", "rules"]);
    let token = Cancellation::new();
    let first_plan = write(&first, "src/a", "first");
    let pending = first.execute(first_plan, &token);
    tokio::pin!(pending);
    pause(pending.as_mut()).await;
    let next = write(&dependent, "src/b", "dependent");
    assert_eq!(dependent.execute(next, &token).await, Err(Error::Conflict));
    let next = write(&other, "src/b", "other");
    other.execute(next, &token).await.unwrap();
    pending.await.unwrap();
    assert_eq!(dependent.read("src/b").unwrap(), "other");
    let mut writer = open(r, &["src/a"]);
    let next = write(&dependent, "src/b", "reviewed");
    let pending = dependent.execute(next, &token);
    tokio::pin!(pending);
    pause(pending.as_mut()).await;
    let next = write(&writer, "src/a", "conflicting");
    assert_eq!(writer.execute(next, &token).await, Err(Error::Conflict));
    pending.await.unwrap();
    assert_eq!(writer.read("src/a").unwrap(), "first");
    assert_eq!(other.read("src/b").unwrap(), "reviewed");
}

#[tokio::test]
async fn both_cancellation_and_dropping_before_commit_release_all_inputs() {
    for drop_wait in [true, false] {
        let root = files();
        let mut first = open(root.path(), &["src/a", "src/b"]);
        let mut other = open(root.path(), &["src/a", "src/b"]);
        let token = Cancellation::new();
        {
            let plan = write(&first, "src/a", "never");
            let pending = first.execute(plan, &token);
            tokio::pin!(pending);
            pause(pending.as_mut()).await;
            if !drop_wait {
                token.cancel();
                assert_eq!(pending.await, Err(Error::Cancelled));
            }
        }
        assert_eq!(first.read("src/a").unwrap(), "before");
        for path in ["src/b", "src/a"] {
            let next = write(&other, path, "ok");
            other.execute(next, &Cancellation::new()).await.unwrap();
            assert_eq!(first.read(path).unwrap(), "ok");
        }
    }
}

#[tokio::test]
async fn external_changes_during_approval_or_before_commit_are_preserved() {
    for (path, replace) in [("src/a", false), ("src/a", true), ("rules", false)] {
        let root = files();
        let mut first = open(root.path(), &["src/a", "rules"]);
        let mut second = open(root.path(), &["src/a", "rules"]);
        let token = Cancellation::new();
        let plan = write(&first, "src/a", "never");
        let stale = write(&second, "src/a", "stale");
        let pending = first.execute(plan, &token);
        tokio::pin!(pending);
        pause(pending.as_mut()).await;
        let target = root.path().join(path);
        if replace {
            let p = root.path().join("new");
            fs::write(&p, "before").unwrap();
            fs::rename(p, &target).unwrap();
        } else {
            fs::write(&target, "external").unwrap();
        }
        assert_eq!(pending.await, Err(Error::Conflict));
        assert_eq!(second.execute(stale, &token).await, Err(Error::Conflict));
        assert_eq!(
            second.read(path).unwrap(),
            if replace { "before" } else { "external" }
        );
        if path != "src/a" {
            assert_eq!(second.read("src/a").unwrap(), "before");
        }
        let approved = write(&second, "src/a", "reviewed");
        second.execute(approved, &token).await.unwrap();
    }
}

#[tokio::test]
async fn external_permission_or_link_changes_cannot_repurpose_the_write() {
    use std::os::unix::fs::PermissionsExt;
    for link in [false, true] {
        let root = files();
        let target = root.path().join("src/a");
        let mut w = open(root.path(), &["src/a", "rules"]);
        let plan = write(&w, "src/a", "never");
        let token = Cancellation::new();
        let pending = w.execute(plan, &token);
        tokio::pin!(pending);
        pause(pending.as_mut()).await;
        if link {
            fs::rename(&target, root.path().join("original")).unwrap();
            symlink("../rules", &target).unwrap();
            assert_eq!(pending.await, Err(Error::Denied));
            assert!(target.is_symlink());
            assert_eq!(
                fs::read_to_string(root.path().join("original")).unwrap(),
                "before"
            );
        } else {
            let mode = fs::metadata(&target).unwrap().permissions().mode() ^ 0o100;
            fs::set_permissions(&target, fs::Permissions::from_mode(mode)).unwrap();
            assert_eq!(pending.await, Err(Error::Conflict));
            assert_eq!(fs::metadata(&target).unwrap().permissions().mode(), mode);
        }
        assert_eq!(fs::read_to_string(target).unwrap(), "before");
    }
}

#[tokio::test]
async fn replacing_the_workspace_during_a_write_preserves_both_trees() {
    let root = files();
    let original = root.path().join("src");
    let moved = root.path().join("saved");
    let mut w = open(&original, &["a"]);
    let plan = write(&w, "a", "never");
    let token = Cancellation::new();
    let pending = w.execute(plan, &token);
    tokio::pin!(pending);
    pause(pending.as_mut()).await;
    fs::rename(&original, &moved).unwrap();
    fs::create_dir(&original).unwrap();
    fs::write(original.join("a"), "replacement").unwrap();
    assert_eq!(pending.await, Err(Error::Conflict));
    assert_eq!(fs::read_to_string(moved.join("a")).unwrap(), "before");
    assert_eq!(
        fs::read_to_string(original.join("a")).unwrap(),
        "replacement"
    );
}
#[tokio::test]
async fn ancestor_redirect_to_the_same_inode_must_not_keep_a_write_grant() {
    let outer = tempfile::tempdir().unwrap();
    let parent = outer.path().join("team");
    let moved = outer.path().join("relocated");
    let project = parent.join("repo");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("a"), "before").unwrap();
    let mut w = open(&project, &["a"]);
    let plan = write(&w, "a", "new contents");
    fs::rename(&parent, &moved).unwrap();
    symlink(&moved, &parent).unwrap();
    let read = w.read("a");
    let fingerprint = w.fingerprint();
    let result = w.execute(plan, &Cancellation::new()).await;
    let saved = fs::read_to_string(moved.join("repo/a")).unwrap();
    assert!(
        read.is_err() && fingerprint.is_err() && result.is_err() && saved == "before",
        "read={read:?} fingerprint_ok={} executed={} observed={saved}",
        fingerprint.is_ok(),
        result.is_ok()
    );
}

#[tokio::test]
async fn every_access_checks_the_canonical_path_and_reselection_is_explicit() {
    for depth in ["repo", "group/dept/repo"] {
        let root = tempfile::tempdir().unwrap();
        let parent = root.path().join("team");
        let moved = root.path().join("saved");
        let project = parent.join(depth);
        let replacement = moved.join(depth);
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("a"), "before").unwrap();
        let mut w = open(&project, &["a"]);
        let plan = write(&w, "a", "never");
        let check = w.plan(Operation::Check).unwrap();
        let id = w.identity().to_owned();
        let token = Cancellation::new();
        fs::rename(&parent, &moved).unwrap();
        symlink("saved", &parent).unwrap();
        assert_eq!(w.identity(), id);
        assert_eq!(w.read("a"), Err(Error::Denied));
        assert_eq!(w.fingerprint(), Err(Error::Denied));
        assert_eq!(w.plan(Operation::Check).unwrap_err(), Error::Denied);
        assert_eq!(
            w.plan(Operation::Write {
                path: "a".into(),
                text: "never".into()
            })
            .unwrap_err(),
            Error::Denied
        );
        assert_eq!(w.execute(plan, &token).await, Err(Error::Denied));
        assert!(matches!(w.start_check(check, &token), Err(Error::Denied)));
        assert!(w.pending_check().is_none());
        assert_eq!(fs::read_to_string(replacement.join("a")).unwrap(), "before");
        let mut fresh = open(&replacement, &["a"]);
        assert_ne!(fresh.identity(), id);
        let approved = write(&fresh, "a", "selected");
        fresh.execute(approved, &token).await.unwrap();
        assert_eq!(fresh.read("a").unwrap(), "selected");
        assert_eq!(w.read("a"), Err(Error::Denied));
    }
}

#[tokio::test]
async fn redirect_at_the_checkpoint_denies_or_cancels_then_releases_and_revalidates() {
    for cancel in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let parent = root.path().join("team");
        let moved = root.path().join("saved");
        let project = parent.join("repo");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("a"), "before").unwrap();
        let mut first = open(&project, &["a"]);
        let mut other = open(&project, &["a"]);
        let token = Cancellation::new();
        let stale = write(&other, "a", "stale");
        {
            let plan = write(&first, "a", "never");
            let pending = first.execute(plan, &token);
            tokio::pin!(pending);
            pause(pending.as_mut()).await;
            fs::rename(&parent, &moved).unwrap();
            symlink(&moved, &parent).unwrap();
            if cancel {
                token.cancel();
            }
            let expected = if cancel {
                Error::Cancelled
            } else {
                Error::Denied
            };
            assert_eq!(pending.await, Err(expected));
        }
        assert_eq!(fs::read_to_string(moved.join("repo/a")).unwrap(), "before");
        fs::remove_file(&parent).unwrap();
        fs::rename(&moved, &parent).unwrap();
        let token = Cancellation::new();
        let mut restored = open(&project, &["a"]);
        assert_eq!(first.identity(), restored.identity());
        assert_eq!(first.read("a").unwrap(), "before");
        let plan = write(&restored, "a", "reviewed");
        restored.execute(plan, &token).await.unwrap();
        assert_eq!(other.execute(stale, &token).await, Err(Error::Conflict));
        assert_eq!(first.read("a").unwrap(), "reviewed");
    }
}

#[test]
fn opening_resolves_a_trusted_ancestor_once_and_rejects_linked_roots() {
    let root = files();
    let alias = root.path().join("alias");
    let real = root.path().join("src");
    symlink(root.path(), &alias).unwrap();
    let through_alias = open(&alias.join("src"), &["a"]);
    assert_eq!(through_alias.identity(), open(&real, &["a"]).identity());
    fs::remove_file(&alias).unwrap();
    fs::create_dir_all(alias.join("src")).unwrap();
    fs::write(alias.join("src/a"), "different").unwrap();
    assert_eq!(through_alias.read("a").unwrap(), "before");
    assert_ne!(
        through_alias.identity(),
        open(&alias.join("src"), &["a"]).identity()
    );
    let shortcut = root.path().join("shortcut");
    symlink(&real, &shortcut).unwrap();
    for path in [shortcut.clone(), shortcut.join(""), shortcut.join(".")] {
        let result = Workspace::open(
            path,
            vec![Grant {
                path: "a".into(),
                writable: true,
            }],
            Command {
                argv: vec!["/usr/bin/true".into()],
                timeout: Duration::from_secs(2),
            },
        );
        assert!(matches!(result, Err(Error::Denied)));
    }
}

#[tokio::test]
async fn two_writes_can_share_a_writable_non_target() {
    let root = files();
    fs::write(root.path().join("common"), "shared").unwrap();
    let mut a = open(root.path(), &["src/a", "common"]);
    let mut b = open(root.path(), &["src/b", "common"]);
    assert!(a.writable("common") && b.writable("common"));
    let left = write(&a, "src/a", "left");
    let right = write(&b, "src/b", "right");
    let token = Cancellation::new();
    let pending = a.execute(left, &token);
    tokio::pin!(pending);
    pause(pending.as_mut()).await;
    b.execute(right, &token).await.unwrap();
    pending.await.unwrap();
    for (p, expected) in [("src/a", "left"), ("src/b", "right"), ("common", "shared")] {
        assert_eq!(fs::read_to_string(root.path().join(p)).unwrap(), expected);
    }
}
