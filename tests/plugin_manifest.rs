use loushang::{
    foundation::json::Error as JsonError,
    harness::plugins::{
        Registry,
        manifest::{Candidate, Directory, Error, Source},
    },
};
use std::{fs, os::unix::fs::symlink};
use tempfile::tempdir;

const BASE: &str = r#"{"version":1,"id":"base","capabilities":[{"name":"lookup","description":"查阅资料","operation":"read"}]}"#;

fn package(id: &str, requires: &[&str]) -> Candidate {
    let deps = requires
        .iter()
        .map(|x| format!(r#""{x}""#))
        .collect::<Vec<_>>()
        .join(",");
    let json = BASE
        .replace("base", id)
        .replace("lookup", &format!("find_{id}"))
        .replace(
            "\"version\"",
            &format!(r#""dependencies":[{deps}],"version""#),
        );
    Candidate::builtin(id, json.as_bytes()).unwrap()
}
fn registry() -> Registry {
    Registry::new(&["read"]).unwrap()
}

#[test]
fn selected_content_is_frozen_and_compatible_with_registry_revision() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("notes.json");
    fs::write(&path, BASE).unwrap();
    let local = Directory::open(dir.path()).unwrap();
    let first = local.inspect("notes.json").unwrap();
    let mut old = registry();
    let rev = old.install_file(&path).unwrap();
    assert_eq!(first.format_version(), 1);
    assert_eq!(first.revision(), &rev);
    assert_eq!(
        first.contributions()[0].description,
        old.inspect(&rev).unwrap()[0].description
    );
    let builtin = Candidate::builtin("notes", BASE.as_bytes()).unwrap();
    assert_eq!(first.revision(), builtin.revision());
    assert_ne!(first.source(), builtin.source());
    assert!(matches!(first.source(),Source::Local{name,..} if name=="notes.json"));
    let second = tempdir().unwrap();
    fs::write(second.path().join("notes.json"), BASE).unwrap();
    let other = Directory::open(second.path())
        .unwrap()
        .inspect("notes.json")
        .unwrap();
    assert_ne!(first.source(), other.source());
    fs::write(&path, format!(" {BASE}")).unwrap();
    let next = local.inspect("notes.json").unwrap();
    assert_eq!(first.source(), next.source());
    assert_ne!(first.revision(), next.revision());
    drop(local);
    fs::remove_file(path).unwrap();
    assert_eq!(first.format_version(), 1);
    assert_eq!(first.revision(), &rev);
    assert_eq!(first.contributions()[0].operation, "read");
}

#[test]
fn finding_names_does_not_read_files_or_follow_user_input() {
    let dir = tempdir().unwrap();
    for name in ["z.json", "foo", "a-2.json", "foo.JSON"] {
        fs::write(dir.path().join(name), b"secret").unwrap();
    }
    fs::create_dir(dir.path().join("nested")).unwrap();
    fs::write(dir.path().join("nested/file.json"), BASE).unwrap();
    let local = Directory::open(dir.path()).unwrap();
    assert_eq!(local.names(), ["a-2.json", "z.json"]);
    assert_eq!(
        local.inspect("z.json").err(),
        Some(Error::Json(JsonError::Syntax))
    );
    fs::write(dir.path().join("new.json"), BASE).unwrap();
    for n in [
        "new.json",
        "../foo.json",
        "/tmp/a.json",
        "nested/file.json",
        "foo",
    ] {
        assert_eq!(local.inspect(n).err(), Some(Error::NotListed));
    }
    let bad = dir.path().join("secret\n.json");
    fs::write(&bad, BASE).unwrap();
    let err = Directory::open(dir.path()).err().unwrap();
    assert_eq!(err, Error::Path);
    assert!(!format!("{err:?} {err}").contains("secret"));
}
#[test]
fn directory_overflow_cannot_yield_a_partial_selection() {
    let dir = tempdir().unwrap();
    for i in 0..256 {
        fs::write(dir.path().join(i.to_string()), "").unwrap();
    }
    assert!(Directory::open(dir.path()).unwrap().names().is_empty());
    fs::write(dir.path().join("a.json"), BASE).unwrap();
    assert_eq!(
        Directory::open(dir.path()).err(),
        Some(Error::DirectoryLimit)
    );
}
#[test]
fn directory_pinning_links_and_non_regular_inputs() {
    use rustix::fs::{CWD, Mode, mkfifoat};
    let dir = tempdir().unwrap();
    let root = dir.path().join("packs");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("normal.json"), BASE).unwrap();
    fs::create_dir(root.join("nested.json")).unwrap();
    fs::write(root.join("hard.json"), BASE).unwrap();
    fs::hard_link(root.join("hard.json"), root.join("another")).unwrap();
    mkfifoat(CWD, root.join("fifo.json"), Mode::RUSR).unwrap();
    symlink(root.join("normal.json"), root.join("link.json")).unwrap();
    let alias = dir.path().join("alias");
    symlink(&root, &alias).unwrap();
    assert!(Directory::open(&alias).is_err());
    assert!(Directory::open(&alias.join("nested.json")).is_err());
    assert!(Directory::open(&root.join("..")).is_err());
    assert!(Directory::open(std::path::Path::new(".")).is_err());
    let local = Directory::open(&root).unwrap();
    for n in ["hard.json", "nested.json", "fifo.json"] {
        assert_eq!(local.inspect(n).err(), Some(Error::UnsafeFile));
    }
    assert!(local.inspect("link.json").is_err());
    fs::rename(&root, dir.path().join("saved")).unwrap();
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("normal.json"),
        BASE.replace("base", "replacement"),
    )
    .unwrap();
    let original = local.inspect("normal.json").unwrap();
    let changed = Directory::open(&root)
        .unwrap()
        .inspect("normal.json")
        .unwrap();
    assert_eq!(original.revision().id, "base");
    assert_eq!(changed.revision().id, "replacement");
    assert_ne!(original.source(), changed.source());
}

#[test]
fn strict_v1_and_diagnostic_privacy() {
    for (data, err) in [
        (
            BASE.replace("\"version\"", r#""v\u0065rsion":1,"version""#),
            Error::Json(JsonError::DuplicateKey),
        ),
        (
            BASE.replace("\"name\"", r#""n\u0061me":"hidden","name""#),
            Error::Json(JsonError::DuplicateKey),
        ),
        (BASE.replace("1,", "1.0,"), Error::Version),
        (BASE.replace("1,", "2,"), Error::Version),
        (
            BASE.replace("1,", r#"1,"grants":["hidden"],"#),
            Error::Schema,
        ),
        (
            BASE.replace("1,", r#"1,"dependencies":["base"],"#),
            Error::Schema,
        ),
        (
            BASE.replace("1,", r#"1,"dependencies":["a","a"],"#),
            Error::Schema,
        ),
        (BASE.replace("查阅资料", "\u{202e}"), Error::Schema),
        (BASE.replace("查阅资料", &"a".repeat(513)), Error::Schema),
        (BASE.replace("查阅资料", "  "), Error::Schema),
        (BASE.replace("lookup", "a:b"), Error::Schema),
        (BASE.replace("read", "cmd;"), Error::Schema),
        (r#"[1,"base",[],[]]"#.into(), Error::Schema),
        (
            r#"{"version":1,"id":"base","capabilities":[["name","text","read"]]}"#.into(),
            Error::Schema,
        ),
        ("[[[[[]]]]]".into(), Error::Json(JsonError::Depth)),
        (
            format!("[{}0]", "0,".repeat(159)),
            Error::Json(JsonError::Values),
        ),
    ] {
        let result = Candidate::builtin("one", data.as_bytes()).err().unwrap();
        assert_eq!(result, err, "{data}");
        assert!(!format!("{result:?} {result}").contains("hidden"));
    }
    assert!(Candidate::builtin("self/grant", BASE.as_bytes()).is_err());
    assert!(Candidate::builtin("one", &[0xff]).is_err());
}

#[test]
fn file_and_embedded_budgets_match_at_limits() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("one.json");
    let exact = format!("{BASE}{}", " ".repeat(65536 - BASE.len()));
    fs::write(&path, &exact).unwrap();
    let d = Directory::open(dir.path()).unwrap();
    assert_eq!(
        d.inspect("one.json").unwrap().revision(),
        Candidate::builtin("x", exact.as_bytes())
            .unwrap()
            .revision()
    );
    let over = format!("{exact} ");
    fs::write(path, &over).unwrap();
    assert_eq!(d.inspect("one.json").err(), Some(Error::Bytes));
    assert_eq!(
        Candidate::builtin("x", over.as_bytes()).err(),
        Some(Error::Bytes)
    );
    let build = |dep: usize, cap: usize| {
        let dependencies = (0..dep)
            .map(|i| format!(r#""d{i}""#))
            .collect::<Vec<_>>()
            .join(",");
        let caps = (0..cap)
            .map(|i| {
                format!(
                    r#"{{"name":"n{i}","operation":"read","description":"{}"}}"#,
                    "x".repeat(512)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        format!(
            r#"{{"version":1,"id":"app","dependencies":[{dependencies}],"capabilities":[{caps}]}}"#
        )
    };
    let max = Candidate::builtin("x", build(16, 32).as_bytes()).unwrap();
    assert_eq!(max.contributions().len(), 32);
    assert_eq!(max.dependencies().len(), 16);
    for (dep, cap) in [(17, 1), (0, 33), (0, 0)] {
        assert_eq!(
            Candidate::builtin("x", build(dep, cap).as_bytes()).err(),
            Some(Error::Schema)
        );
    }
    let mut batch = (0..64)
        .map(|i| package(&format!("p{i}"), &[]))
        .collect::<Vec<_>>();
    assert_eq!(registry().preview(&batch).unwrap().len(), 64);
    batch.push(package("overflow", &[]));
    assert_eq!(registry().preview(&batch).err(), Some(Error::PackageLimit));
}

#[test]
fn ready_order_is_stable_across_user_selections() {
    let mut selected = [
        package("z", &[]),
        package("b", &["c"]),
        package("c", &[]),
        package("a", &["b", "c"]),
    ];
    let r = registry();
    assert!(r.preview(&[]).unwrap().is_empty());
    for _ in 0..4 {
        let ordered = r.preview(&selected).unwrap();
        assert_eq!(
            ordered
                .iter()
                .map(|p| p.revision().id.as_str())
                .collect::<Vec<_>>(),
            ["c", "b", "a", "z"]
        );
        selected.rotate_left(1);
    }
    assert_eq!(
        r.preview(&[package("a", &["b"]), package("b", &["c"])])
            .err(),
        Some(Error::Missing(1, 0))
    );
    let cyc = [
        package("a", &["b"]),
        package("b", &["c"]),
        package("c", &["b"]),
    ];
    assert_eq!(r.preview(&cyc).err(), Some(Error::Cycle(vec![1, 2, 1])));
}
#[test]
fn preview_distinguishes_conflicts_and_preserves_live_handles() {
    let mut r = registry();
    let rev = r.install(BASE).unwrap();
    r.enable(&rev, &["read"]).unwrap();
    let h = r.bind("lookup").unwrap();
    let make = |label: &str, text: &str| Candidate::builtin(label, text.as_bytes()).unwrap();
    let replace = BASE.replace("lookup", "next");
    assert!(r.preview(&[make("x", &replace)]).is_ok());
    assert!(r.bind("next").is_err());
    assert_eq!(
        r.preview(&[package("x", &[]), make("x", BASE)]).err(),
        Some(Error::DuplicateSource(0, 1))
    );
    assert_eq!(
        r.preview(&[make("x", BASE), make("y", &replace)]).err(),
        Some(Error::DuplicateId(0, 1))
    );
    assert_eq!(
        r.preview(&[make("x", BASE), make("y", &BASE.replace("base", "other"))])
            .err(),
        Some(Error::NameConflict((0, 0), (1, 0)))
    );
    assert_eq!(
        r.preview(&[make("x", &BASE.replace("lookup", "read"))])
            .err(),
        Some(Error::ReservedName(0, 0))
    );
    assert_eq!(
        r.preview(&[make("x", &BASE.replace("read", "write"))])
            .err(),
        Some(Error::UnknownOperation(0, 0))
    );
    assert_eq!(
        r.preview(&[package("x", &["base"])]).err(),
        Some(Error::Missing(0, 0))
    );
    assert_eq!(r.resolve(&h), Ok("read"));
    assert_eq!(r.active().count(), 1);
    r.install(&BASE.replace("base", "x").replace("lookup", "next"))
        .unwrap();
}
