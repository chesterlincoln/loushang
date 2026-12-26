use loushang::harness::{Action, Binding, Error, Session, SessionDirectory, State};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
};
fn home() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}
fn binding(name: &str) -> Binding {
    Binding {
        session: name.into(),
        workspace: "repo".into(),
        model: "prior".into(),
        product: "notes".into(),
    }
}
fn begin(root: &Path, id: &str, prompt: &str) -> Session {
    let mut s = Session::open(root, binding(id)).unwrap();
    s.apply(
        "go",
        Action::Begin {
            prompt: prompt.into(),
        },
    )
    .unwrap();
    s
}
#[test]
fn lists_deduplicated_names_before_reading_the_selected_log() {
    let root = home();
    let dir = root.path();
    let mut s = begin(dir, "z", "private");
    let _other = Session::open(dir, binding("A")).unwrap();
    for name in [
        "other.tmp",
        "-bad.name.json",
        "a.LOCK",
        ".json",
        "unfinished.lock",
    ] {
        fs::write(dir.join(name), []).unwrap();
    }
    fs::set_permissions(
        dir.join("unfinished.lock"),
        fs::Permissions::from_mode(0o600),
    )
    .unwrap();
    let index = SessionDirectory::scan(dir).unwrap();
    assert_eq!(index.ids(), ["A", "unfinished", "z"]);
    assert_eq!(index.summary("unfinished").err(), Some(Error::Busy));
    assert_eq!(index.summary("../z").err(), Some(Error::Invalid));
    assert_eq!(index.summary("A").unwrap().revision(), 0);
    let selected = index.summary("z").unwrap();
    assert_eq!(selected.binding(), &binding("z"));
    assert_eq!(selected.revision(), 1);
    assert_eq!(selected.state(), &State::Running);
    assert!(!selected.legacy_resolution());
    assert_eq!(
        index.preview(&selected).unwrap().find("go").unwrap().action,
        Action::Begin {
            prompt: "private".into()
        }
    );
    assert_eq!(s.state(), &State::Running);
    s.apply(
        "done",
        Action::Finish {
            reason: "done".into(),
            success: true,
        },
    )
    .unwrap();
    assert_eq!(index.preview(&selected).err(), Some(Error::Stale));
    assert_eq!(index.summary("z").unwrap().revision(), 2);
}
#[test]
fn selection_is_local_to_a_scan_and_checks_same_length_content() {
    let a = home();
    let b = home();
    drop(begin(a.path(), "s", "first"));
    drop(begin(b.path(), "s", "later"));
    let index = SessionDirectory::scan(a.path()).unwrap();
    let item = index.summary("s").unwrap();
    for root in [a.path(), b.path()] {
        let another = SessionDirectory::scan(root).unwrap();
        assert_eq!(another.preview(&item).err(), Some(Error::Stale));
    }
    fs::copy(b.path().join("s.json"), a.path().join("s.json")).unwrap();
    assert_eq!(index.summary("s").unwrap().revision(), 1);
    assert_eq!(index.preview(&item).err(), Some(Error::Stale));
}
#[test]
fn an_error_is_local_and_disappearance_never_creates_a_new_log() {
    let root = home();
    let p = root.path();
    drop(begin(p, "good", "x"));
    drop(begin(p, "gone", "x"));
    fs::copy(p.join("good.json"), p.join("wrong.json")).unwrap();
    symlink("good.json", p.join("link.json")).unwrap();
    fs::write(p.join("bad.json"), b"{").unwrap();
    fs::set_permissions(p.join("bad.json"), fs::Permissions::from_mode(0o600)).unwrap();
    let index = SessionDirectory::scan(p).unwrap();
    let summary = index.summary("gone").unwrap();
    fs::remove_file(p.join("gone.json")).unwrap();
    assert_eq!(index.summary("gone").err(), Some(Error::Corrupt));
    fs::remove_file(p.join("gone.lock")).unwrap();
    assert_eq!(index.preview(&summary).err(), Some(Error::Stale));
    assert_eq!(index.summary("wrong").err(), Some(Error::Binding));
    assert_eq!(index.summary("link").err(), Some(Error::Denied));
    assert_eq!(index.summary("bad").err(), Some(Error::Corrupt));
    assert_eq!(index.summary("good").unwrap().revision(), 1);
    assert!(!p.join("gone.json").exists() && !p.join("gone.lock").exists());
    drop(begin(p, "fresh", "x"));
    assert_eq!(index.summary("fresh").err(), Some(Error::Invalid));
}
#[test]
fn replacement_or_revoked_access_stops_disclosure() {
    let outer = home();
    let dir = outer.path().join("sessions");
    let make = || {
        fs::create_dir(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        drop(begin(&dir, "s", "data"));
    };
    make();
    let index = SessionDirectory::scan(&dir).unwrap();
    let old = index.summary("s").unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(index.summary("s").err(), Some(Error::Denied));
    fs::rename(&dir, outer.path().join("old")).unwrap();
    make();
    assert_eq!(index.preview(&old).err(), Some(Error::Stale));
    assert_eq!(index.summary("s").err(), Some(Error::Stale));
}
#[test]
fn enumeration_limit_includes_unrelated_names() {
    let root = home();
    for n in 0..4096 {
        fs::write(root.path().join(n.to_string()), []).unwrap();
    }
    assert!(
        SessionDirectory::scan(root.path())
            .unwrap()
            .ids()
            .is_empty()
    );
    fs::write(root.path().join("one.lock"), []).unwrap();
    assert_eq!(
        SessionDirectory::scan(root.path()).err(),
        Some(Error::Capacity)
    );
}

#[test]
fn deletion_or_alias_of_the_private_root_does_not_change_the_selected_source() {
    let outer = home();
    let root = outer.path().join("data");
    fs::create_dir(&root).unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    drop(begin(&root, "old", "x"));
    let alias = outer.path().join("alias");
    symlink(&root, &alias).unwrap();
    assert_eq!(SessionDirectory::scan(&alias).err(), Some(Error::Denied));
    assert_eq!(
        SessionDirectory::scan(Path::new(".")).err(),
        Some(Error::Denied)
    );
    let index = SessionDirectory::scan(&root).unwrap();
    let selected = index.summary("old").unwrap();
    fs::rename(&root, outer.path().join("moved")).unwrap();
    assert_eq!(index.preview(&selected).err(), Some(Error::Denied));
}
#[test]
fn an_old_human_resolution_can_only_be_previewed() {
    use loushang::harness::Entry;
    use sha2::{Digest, Sha256};
    let dir = home();
    let b = binding("archive");
    let mut s = begin(dir.path(), "archive", "edit");
    for (op, action) in [
        (
            "tools",
            Action::Assistant {
                text: String::new(),
                calls: vec!["edit".into()],
            },
        ),
        (
            "ask",
            Action::Propose {
                call: "edit".into(),
                version: "v".into(),
                summary: "edit".into(),
                expires: 5,
            },
        ),
        (
            "yes",
            Action::Decide {
                proposal: 3,
                approve: true,
                version: "v".into(),
                now: 1,
            },
        ),
        ("lost", Action::Interrupt),
    ] {
        s.apply(op, action).unwrap();
    }
    let mut entries = s.since(0).unwrap().to_vec();
    drop(s);
    entries.push(Entry {
        sequence: 6,
        op: "old".into(),
        action: Action::Resolve {
            note: "reviewed".into(),
        },
    });
    let digest = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(&b, &entries)).unwrap())
    );
    let data = serde_json::json!({"format":1,"binding":b,"entries":entries,"digest":digest});
    fs::write(dir.path().join("archive.json"), data.to_string()).unwrap();
    let index = SessionDirectory::scan(dir.path()).unwrap();
    let item = index.summary("archive").unwrap();
    assert_eq!(item.state(), &State::Idle);
    assert!(item.legacy_resolution());
    assert_eq!(index.prepare_resume(&item).err(), Some(Error::Version));
    assert_eq!(index.preview(&item).unwrap().since(0).unwrap(), entries);
    assert_eq!(Session::open(dir.path(), b).err(), Some(Error::Version));
}

#[test]
fn the_directory_path_is_checked_component_by_component() {
    let outer = home();
    let sub = outer.path().join("store");
    fs::create_dir(&sub).unwrap();
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o700)).unwrap();
    symlink(outer.path(), outer.path().join("alias")).unwrap();
    for path in [
        outer.path().join("alias/store"),
        sub.join("../store"),
        sub.join("missing"),
    ] {
        assert_eq!(SessionDirectory::scan(&path).err(), Some(Error::Denied));
    }
    let index = SessionDirectory::scan(&sub).unwrap();
    assert!(index.ids().is_empty());
    assert_eq!(fs::read_dir(&sub).unwrap().count(), 0);
}

#[test]
fn unsafe_or_unreadable_candidates_do_not_hide_valid_names() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt, os::unix::net::UnixListener};
    let root = home();
    let dir = root.path();
    fs::write(
        dir.join(OsString::from_vec(vec![0xff, b'.', b'j', b's', b'o', b'n'])),
        [],
    )
    .unwrap();
    drop(begin(dir, "ok", "private"));
    fs::create_dir(dir.join("block.json")).unwrap();
    // Use a short directory alias only to create the socket under a deep TMPDIR.
    use std::os::fd::AsRawFd;
    let parent = fs::File::open(dir).unwrap();
    let _socket =
        UnixListener::bind(format!("/proc/self/fd/{}/socket.lock", parent.as_raw_fd())).unwrap();
    rustix::fs::mkfifoat(
        rustix::fs::CWD,
        dir.join("pipe.json"),
        rustix::fs::Mode::RUSR,
    )
    .unwrap();
    fs::copy(dir.join("ok.json"), dir.join("hard.json")).unwrap();
    fs::hard_link(dir.join("hard.json"), dir.join("link")).unwrap();
    let large = dir.join("large.json");
    fs::File::create(&large)
        .unwrap()
        .set_len(32 * 1024 * 1024 + 1)
        .unwrap();
    let origin = dir.join("new.json");
    fs::write(&origin, br#"{"format":500}"#).unwrap();
    for file in [large, origin] {
        fs::set_permissions(file, fs::Permissions::from_mode(0o600)).unwrap();
    }
    let index = SessionDirectory::scan(dir).unwrap();
    assert_eq!(
        index.ids(),
        ["block", "hard", "large", "new", "ok", "pipe", "socket"]
    );
    for id in ["block", "hard", "pipe", "socket"] {
        assert_eq!(index.summary(id).err(), Some(Error::Denied));
    }
    assert_eq!(index.summary("new").err(), Some(Error::Version));
    assert_eq!(index.summary("large").err(), Some(Error::Capacity));
    assert_eq!(index.summary("ok").unwrap().revision(), 1);
}

#[test]
fn a_live_writer_exposes_at_most_one_exact_revision() {
    let root = home();
    let mut s = begin(root.path(), "live", "prompt");
    let index = SessionDirectory::scan(root.path()).unwrap();
    let gate = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            gate.wait();
            for i in 0..64 {
                s.apply(
                    &format!("line-{i}"),
                    Action::Assistant {
                        text: format!("part-{i}"),
                        calls: vec![],
                    },
                )
                .unwrap();
            }
        });
        gate.wait();
        for _ in 0..100 {
            let item = match index.summary("live") {
                Ok(item) => item,
                Err(Error::Busy) => continue,
                Err(e) => panic!("{e:?}"),
            };
            match index.preview(&item) {
                Ok(snapshot) => {
                    assert_eq!(snapshot.revision(), item.revision());
                    for (n, entry) in snapshot.since(1).unwrap().iter().enumerate() {
                        assert_eq!(entry.op, format!("line-{n}"));
                    }
                }
                Err(Error::Busy | Error::Stale) => {}
                Err(e) => panic!("{e:?}"),
            }
        }
    });
    let item = index.summary("live").unwrap();
    assert_eq!(item.revision(), 65);
    assert_eq!(
        index.preview(&item).unwrap().since(0).unwrap(),
        s.since(0).unwrap()
    );
}

#[test]
fn selected_bytes_may_be_republished_but_not_reformatted_or_rebound() {
    let root = home();
    let dir = root.path();
    drop(begin(dir, "s", "write"));
    let file = dir.join("s.json");
    let contents = fs::read(&file).unwrap();
    fs::remove_file(dir.join("s.lock")).unwrap();
    let index = SessionDirectory::scan(dir).unwrap();
    let item = index.summary("s").unwrap();
    let publish = |data: &[u8]| {
        use std::io::Write;
        let mut f = tempfile::NamedTempFile::new_in(dir).unwrap();
        f.write_all(data).unwrap();
        f.persist(&file).unwrap();
    };
    publish(&contents);
    assert_eq!(index.preview(&item).unwrap().revision(), 1);
    let mut changed = contents;
    changed.push(b' ');
    publish(&changed);
    assert_eq!(index.preview(&item).err(), Some(Error::Stale));
    let later = index.summary("s").unwrap();
    let other = home();
    let mut b = binding("s");
    b.workspace = "other".into();
    let mut s = Session::open(other.path(), b).unwrap();
    s.apply(
        "go",
        Action::Begin {
            prompt: "write".into(),
        },
    )
    .unwrap();
    publish(&fs::read(other.path().join("s.json")).unwrap());
    assert_eq!(index.preview(&later).err(), Some(Error::Stale));
    assert_eq!(index.summary("s").unwrap().binding().workspace, "other");
    assert!(!dir.join("s.lock").exists());
}
#[test]
fn enumeration_without_directory_search_permission_is_denied() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    let dir = home();
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o400)).unwrap();
    let result = SessionDirectory::scan(dir.path()).err();
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(result, Some(Error::Denied));
}
