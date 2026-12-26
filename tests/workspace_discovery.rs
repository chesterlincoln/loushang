use loushang::hosting::{
    Cancellation, Error,
    discovery::{Discovery, Found, Location, Query::*, Report},
};
use std::{
    fs,
    os::unix::{
        ffi::OsStrExt,
        fs::{PermissionsExt, symlink},
    },
    path::Path,
    process::Command,
};
use tempfile::{TempDir, tempdir};

fn project() -> TempDir {
    let t = tempdir().unwrap();
    fs::create_dir_all(t.path().join("src/nested")).unwrap();
    fs::write(
        t.path().join("Cargo.toml"),
        "[package]\nname='fixture'\nversion='1.0.0'\n",
    )
    .unwrap();
    t
}
fn scope(root: &Path) -> Discovery {
    Discovery::open(root, "src", &["rs"]).unwrap()
}
fn err<T>(r: Result<T, Error>, expected: Error) {
    assert_eq!(r.err(), Some(expected))
}
fn names(r: &Report) -> Vec<&str> {
    r.files().iter().map(Found::path).collect()
}
fn git(root: &Path, args: &[&str]) {
    let out = Command::new("/usr/bin/git")
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args(["-c", "core.hooksPath=/dev/null"])
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(out.status.success(), "{:?}", out.status);
}

#[test]
fn broad_project_finds_user_work_and_ignored_files_without_touching_index() {
    let t = project();
    let root = t.path();
    git(root, &["init", "-q", "--template="]);
    fs::write(root.join("src/lib.rs"), "pub fn original() {}\n").unwrap();
    fs::write(root.join(".gitignore"), "src/cache.rs\n").unwrap();
    git(root, &["add", "src/lib.rs"]);
    fs::write(root.join("src/lib.rs"), "// user\npub fn changed() {}\n").unwrap();
    let index = fs::read(root.join(".git/index")).unwrap();
    for i in 0..90 {
        fs::write(root.join(format!("src/nested/a{i}.rs")), "// unrelated").unwrap();
    }
    let d = scope(root);
    let c = Cancellation::new();
    let before = d.inspect(List, &c).unwrap();
    assert_eq!(before.files().len(), 91);
    assert!(!before.has_omissions());
    for path in ["src/cache.rs", "src/new.rs", "other.rs"] {
        fs::write(root.join(path), "// changed").unwrap();
    }
    assert_eq!(
        names(&d.inspect(Path("nested/a89.rs"), &c).unwrap()),
        ["src/nested/a89.rs"]
    );
    let report = d.inspect(Literal("changed"), &c).unwrap();
    assert_eq!(names(&report), ["src/cache.rs", "src/lib.rs", "src/new.rs"]);
    assert_eq!(
        d.read(&report.files()[1], &c).unwrap(),
        "// user\npub fn changed() {}\n"
    );
    assert_eq!(fs::read(root.join(".git/index")).unwrap(), index);
    assert_eq!(
        fs::read(root.join("src/lib.rs")).unwrap(),
        b"// user\npub fn changed() {}\n"
    );
    assert_eq!(fs::read(root.join("src/new.rs")).unwrap(), b"// changed");
}
#[test]
fn exact_positions_and_literal_no_pattern_or_shell() {
    let t = project();
    let root = t.path();
    let body = "鱼\r\n上海上海\n上海\naaa\n$(*.rs)";
    fs::write(root.join("src/a.rs"), body).unwrap();
    let c = Cancellation::new();
    let d = scope(root);
    let r = d.inspect(Literal("上海"), &c).unwrap();
    assert_eq!(
        r.files()[0].locations(),
        &[
            Location { line: 2, byte: 5 },
            Location { line: 2, byte: 11 },
            Location { line: 3, byte: 18 }
        ]
    );
    assert_eq!(d.read(&r.files()[0], &c).unwrap(), body);
    assert_eq!(
        d.inspect(Literal("aa"), &c).unwrap().files()[0]
            .locations()
            .len(),
        1
    );
    assert!(d.inspect(Path("*.rs"), &c).unwrap().files().is_empty());
    assert!(d.inspect(Literal(".*"), &c).unwrap().files().is_empty());
    assert_eq!(
        names(&d.inspect(Literal("$(*.rs)"), &c).unwrap()),
        ["src/a.rs"]
    );
    assert!(
        d.inspect(Path("src/a"), &c).unwrap().files()[0]
            .locations()
            .is_empty()
    );
    assert!(d.inspect(Path("src/A"), &c).unwrap().files().is_empty());
}

#[test]
fn validate_explicit_scope_and_reject_untrusted_names() {
    let t = project();
    let root = t.path();
    let c = Cancellation::new();
    for tree in [
        "",
        "..",
        "src/../src",
        "/src",
        "src/.",
        "src/",
        "src//nested",
        "-flag",
        ".hidden",
        "target",
        "nOde_modules",
        "id_rsa",
        "src/s.key",
        "src/a.p12",
        "src/a.pfx",
        "src/a.env",
        "src/id_ed25519",
        "src/credentials",
        "src/secrets.toml",
        "bad name",
    ] {
        if tree.starts_with("src/") || !tree.contains('/') && !tree.starts_with("..") {
            fs::create_dir_all(root.join(tree)).unwrap();
        }
        err(Discovery::open(root, tree, &["rs"]), Error::Denied);
    }
    for p in [
        root.join("."),
        root.join("src/.."),
        root.join("src//nested"),
        "src".into(),
    ] {
        err(Discovery::open(p, ".", &["rs"]), Error::Denied)
    }
    for ext in [
        vec![],
        vec![""],
        vec![".rs"],
        vec!["*"],
        vec!["rs", "rs"],
        vec!["r/s"],
    ] {
        err(Discovery::open(root, ".", &ext), Error::Denied);
    }
    err(Discovery::open(root, ".", &["rs"; 17]), Error::Limit);
    err(
        Discovery::open(root, ".", &["abcdefghijklmnopq"]),
        Error::Limit,
    );
    let d = scope(root);
    for s in ["", "abc\n", "\r", "abc\0"] {
        err(d.inspect(Path(s), &c), Error::Denied);
        err(d.inspect(Literal(s), &c), Error::Denied);
    }
    d.inspect(Path(&"好".repeat(85)), &c).unwrap();
    d.inspect(Literal(&"x".repeat(256)), &c).unwrap();
    err(d.inspect(Literal(&"x".repeat(257)), &c), Error::Limit);
}
#[test]
fn excludes_secrets_links_and_nonregulars_even_with_matching_suffix() {
    use rustix::fs::{CWD, Mode, mkfifoat};
    let t = project();
    let root = t.path();
    let c = Cancellation::new();
    let private = tempdir().unwrap();
    fs::write(private.path().join("real.rs"), "TOKEN").unwrap();
    fs::hard_link(private.path().join("real.rs"), root.join("src/hard.rs")).unwrap();
    symlink(private.path().join("real.rs"), root.join("src/link.rs")).unwrap();
    symlink(private.path(), root.join("src/alias")).unwrap();
    mkfifoat(CWD, root.join("src/pipe.rs"), Mode::RUSR).unwrap();
    for entry in [
        "src/.git/config.rs",
        "src/.dot.rs",
        "src/key.PEM",
        "src/Credentials.json",
        "src/secrets.json",
        "src/credentials/inside.rs",
        "src/target/a.rs",
        "src/NODE_MODULES/b.rs",
        "src/id_rsa/x.rs",
        "src/-input.rs",
        "src/not.RS",
    ] {
        let path = root.join(entry);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "TOKEN").unwrap();
    }
    fs::write(
        root.join("src")
            .join(std::ffi::OsStr::from_bytes(b"\xff.rs")),
        "TOKEN",
    )
    .unwrap();
    fs::write(root.join("src/ok.rs"), "valid").unwrap();
    let d = Discovery::open(root, "src", &["rs", "json", "PEM"]).unwrap();
    let r = d.inspect(List, &c).unwrap();
    assert!(r.has_omissions());
    assert_eq!(names(&r), ["src/ok.rs"]);
    assert!(d.inspect(Literal("TOKEN"), &c).unwrap().files().is_empty());
    err(Discovery::open(root, "src/alias", &["rs"]), Error::Denied);
    err(
        Discovery::open(root, "src/credentials", &["rs"]),
        Error::Denied,
    );
}
#[test]
fn metadata_only_then_check_plain_text() {
    use rustix::{fs::inotify::*, io::Errno};
    use std::mem::MaybeUninit;
    let t = project();
    let root = t.path();
    let c = Cancellation::new();
    fs::write(root.join("src/a.rs"), [0xff]).unwrap();
    fs::write(root.join("src/b.rs"), b"match\0").unwrap();
    fs::write(root.join("src/c.rs"), "match").unwrap();
    let watch = init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC).unwrap();
    for p in ["src/a.rs", "src/b.rs", "src/c.rs"] {
        add_watch(&watch, root.join(p), WatchFlags::ACCESS).unwrap();
    }
    let mut buffer = [MaybeUninit::uninit(); 512];
    let mut events = Reader::new(watch, &mut buffer);
    let d = scope(root);
    let r = d.inspect(List, &c).unwrap();
    assert_eq!(names(&r), ["src/a.rs", "src/b.rs", "src/c.rs"]);
    assert!(!r.has_omissions());
    assert_eq!(names(&d.inspect(Path("a.rs"), &c).unwrap()), ["src/a.rs"]);
    assert!(matches!(events.next(), Err(Errno::WOULDBLOCK)));
    let hits = d.inspect(Literal("match"), &c).unwrap();
    assert!(events.next().is_ok());
    assert_eq!(names(&hits), ["src/c.rs"]);
    assert!(hits.has_omissions());
    for f in &r.files()[..2] {
        err(d.read(f, &c), Error::Denied);
    }
}
#[test]
fn stale_modified_replaced_permissions_and_hardlink() {
    let t = project();
    let root = t.path();
    let c = Cancellation::new();
    let d = scope(root);
    let p = root.join("src/a.rs");
    fs::write(&p, "fn foo(){}").unwrap();
    let r = d.inspect(Literal("foo"), &c).unwrap();
    fs::write(&p, "fn bar(){}").unwrap();
    err(d.read(&r.files()[0], &c), Error::Conflict);
    let r = d.inspect(List, &c).unwrap();
    fs::write(root.join("new"), "fn bar(){}").unwrap();
    fs::rename(root.join("new"), &p).unwrap();
    err(d.read(&r.files()[0], &c), Error::Conflict);
    let r = d.inspect(List, &c).unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o400)).unwrap();
    err(d.read(&r.files()[0], &c), Error::Conflict);
    let r = d.inspect(List, &c).unwrap();
    fs::hard_link(&p, root.join("copy")).unwrap();
    err(d.read(&r.files()[0], &c), Error::Conflict);
    assert!(d.inspect(List, &c).unwrap().files().is_empty());
}
#[test]
fn parent_alias_and_subtree_replacement_are_not_retargeted() {
    let t = tempdir().unwrap();
    let parent = t.path().join("parent");
    let root = parent.join("repo");
    fs::create_dir_all(root.join("src")).unwrap();
    let c = Cancellation::new();
    fs::write(root.join("src/a.rs"), "initial").unwrap();
    let d = scope(&root);
    let r = d.inspect(List, &c).unwrap();
    let moved = t.path().join("moved");
    fs::rename(&parent, &moved).unwrap();
    symlink(&moved, &parent).unwrap();
    err(Discovery::open(&root, "src", &["rs"]), Error::Denied);
    err(d.read(&r.files()[0], &c), Error::Denied);
    err(d.inspect(List, &c), Error::Denied);
    fs::remove_file(&parent).unwrap();
    fs::rename(&moved, &parent).unwrap();
    assert_eq!(d.read(&r.files()[0], &c).unwrap(), "initial");
    fs::rename(root.join("src"), root.join("old")).unwrap();
    fs::create_dir(root.join("src")).unwrap();
    err(d.inspect(List, &c), Error::Conflict);
    err(d.read(&r.files()[0], &c), Error::Conflict);
    let d = scope(&root);
    fs::rename(&root, parent.join("old")).unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    err(d.inspect(List, &c), Error::Conflict);
}
#[test]
fn cancellation_and_scope_generation() {
    let t = project();
    let root = t.path();
    let c = Cancellation::new();
    fs::write(root.join("src/a.rs"), "old").unwrap();
    let d = scope(root);
    let r = d.inspect(List, &c).unwrap();
    let next = scope(root);
    err(next.read(&r.files()[0], &c), Error::Denied);
    c.cancel();
    for q in [List, Path(""), Literal("old")] {
        err(d.inspect(q, &c), Error::Cancelled);
    }
    err(next.read(&r.files()[0], &c), Error::Cancelled);
    drop(d);
    err(
        scope(root).read(&r.files()[0], &Cancellation::new()),
        Error::Denied,
    );
}
#[test]
fn inclusive_hits_then_abort_whole_response() {
    let t = project();
    let root = t.path();
    let c = Cancellation::new();
    let d = scope(root);
    fs::write(root.join("src/a.rs"), "x".repeat(4096)).unwrap();
    assert_eq!(
        d.inspect(Literal("x"), &c).unwrap().files()[0]
            .locations()
            .len(),
        4096
    );
    fs::write(root.join("src/b.rs"), "x").unwrap();
    err(d.inspect(Literal("x"), &c), Error::Limit);
}
#[test]
fn byte_budget_includes_invalid_and_nonmatching_files() {
    let t = project();
    let root = t.path();
    let c = Cancellation::new();
    let d = scope(root);
    let size = 256 * 1024;
    for i in 0..64 {
        fs::write(
            root.join(format!("src/{i}.rs")),
            vec![if i == 0 { 255 } else { 65 }; size],
        )
        .unwrap();
    }
    fs::write(root.join("src/ignored.rs"), vec![65; size + 1]).unwrap();
    let list = d.inspect(List, &c).unwrap();
    assert_eq!(list.files().len(), 64);
    assert!(list.has_omissions());
    assert_eq!(d.read(&list.files()[1], &c).unwrap().len(), size);
    assert!(d.inspect(Literal("B"), &c).unwrap().files().is_empty());
    fs::write(root.join("src/extra.rs"), "B").unwrap();
    err(d.inspect(Literal("B"), &c), Error::Limit);
}
#[test]
fn candidate_and_directory_budgets_include_unmatched_and_excluded() {
    let t = tempdir().unwrap();
    let root = t.path();
    let c = Cancellation::new();
    let d = Discovery::open(root, ".", &["rs"]).unwrap();
    for i in 0..2048 {
        fs::write(root.join(format!("{i}.rs")), "").unwrap();
    }
    assert_eq!(d.inspect(List, &c).unwrap().files().len(), 2048);
    fs::write(root.join("extra.rs"), "").unwrap();
    err(d.inspect(Path("absent"), &c), Error::Limit);
    fs::remove_file(root.join("extra.rs")).unwrap();
    for i in 2048..8192 {
        fs::write(root.join(format!(".{i}")), "").unwrap();
    }
    assert_eq!(d.inspect(List, &c).unwrap().files().len(), 2048);
    fs::write(root.join(".extra"), "").unwrap();
    err(d.inspect(List, &c), Error::Limit);
}
#[test]
fn depth_budget_from_selected_tree() {
    let t = project();
    let root = t.path();
    let c = Cancellation::new();
    let d = scope(root);
    let deepest = root.join("src").join("d/".repeat(32));
    fs::create_dir_all(&deepest).unwrap();
    fs::write(deepest.join("file.rs"), "a").unwrap();
    assert_eq!(d.inspect(List, &c).unwrap().files().len(), 1);
    fs::create_dir(deepest.join("next")).unwrap();
    err(d.inspect(List, &c), Error::Limit);
    assert_eq!(
        Discovery::open(root, "src/d", &["rs"])
            .unwrap()
            .inspect(List, &c)
            .unwrap()
            .files()
            .len(),
        1
    );
}

#[test]
fn explicit_root_scope_and_component_boundaries() {
    let t = project();
    let root = t.path();
    let c = Cancellation::new();
    let d = Discovery::open(root, ".", &["toml", "rs"]).unwrap();
    let dir = format!(
        "{}/{}/{}",
        "x".repeat(128),
        "y".repeat(128),
        "z".repeat(128)
    );
    fs::create_dir_all(root.join(&dir)).unwrap();
    let chosen = format!("{dir}/{}.rs", "a".repeat(122));
    assert_eq!(chosen.len(), 512);
    fs::write(root.join(&chosen), "").unwrap();
    fs::write(
        root.join(format!("{dir}/{}.rs", "a".repeat(123))),
        "not allowed",
    )
    .unwrap();
    fs::write(root.join(format!("{}.rs", "x".repeat(126))), "not allowed").unwrap();
    let r = d.inspect(List, &c).unwrap();
    assert_eq!(names(&r), ["Cargo.toml", &chosen]);
    assert!(r.has_omissions());
    assert!(d.read(&r.files()[1], &c).unwrap().is_empty());
    assert!(
        d.inspect(Literal("not allowed"), &c)
            .unwrap()
            .files()
            .is_empty()
    );
}
#[test]
fn nested_links_after_discovery_cannot_redirect_reads() {
    let t = project();
    let root = t.path();
    let c = Cancellation::new();
    let d = scope(root);
    let old = root.join("src/nested");
    let moved = root.join("other");
    fs::write(old.join("test.rs"), "initial").unwrap();
    let r = d.inspect(Path("test"), &c).unwrap();
    fs::rename(&old, &moved).unwrap();
    symlink(&moved, &old).unwrap();
    err(d.read(&r.files()[0], &c), Error::Denied);
    assert!(
        d.inspect(Literal("initial"), &c)
            .unwrap()
            .files()
            .is_empty()
    );
    fs::remove_file(&old).unwrap();
    fs::create_dir(&old).unwrap();
    symlink(moved.join("test.rs"), old.join("test.rs")).unwrap();
    err(d.read(&r.files()[0], &c), Error::Conflict);
    assert!(d.inspect(List, &c).unwrap().files().is_empty());
}
