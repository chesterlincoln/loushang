use loushang::harness::plugins::{
    manifest::Error as Manifest,
    resources::{Action, Kind, Package, skills::*},
};
use std::{fs, path::Path};
const BASE: &[u8] = include_bytes!("../data/resources/base.json");
const PEER: &str = include_str!("../data/resources/peer.json");
const RAW: &[u8] = include_bytes!("../data/skills/SKILL.md");
fn root(path: &Path) -> Root<'_> {
    Root {
        path,
        rank: Rank::Temporary,
        required: true,
    }
}
fn file(path: &Path, name: &str, desc: &str, body: &str) {
    fs::create_dir_all(path).unwrap();
    fs::write(
        path.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: {desc}\n---\n{body}"),
    )
    .unwrap();
}
#[test]
fn maximum_native_group_preserves_original_while_preparing_replacement_and_rejects_bad_packages() {
    let t = tempfile::tempdir().unwrap();
    let roots = [root(t.path())];
    let mut l = Library::new().unwrap();
    for marker in ["a", "b"] {
        for n in 0..64 {
            file(
                &t.path().join(n.to_string()),
                &format!("n-{n}"),
                &"d".repeat(512),
                &marker.repeat(32768),
            );
        }
        let p = l
            .discover(&roots, vec![], Policy::default(), || Ok(()))
            .unwrap();
        assert_eq!(p.report().entries.len(), 64);
        let grants = p
            .report()
            .sources
            .iter()
            .map(|s| p.grant(&s.source, &s.revision, &[Kind::Skill]).unwrap())
            .collect();
        if marker == "b" {
            let old = l.bind(Kind::Skill, "n-0").unwrap();
            assert_eq!(
                l.load(&old, Action::Preview, |_| Ok(())).unwrap().text(),
                "a".repeat(32768)
            );
        }
        l.replace(p, grants, |_, _| Ok(())).unwrap();
    }
    let ticket = l.bind(Kind::Skill, "n-63").unwrap();
    let base = || Package::builtin("room", BASE).unwrap();
    let other = Package::builtin("peer", PEER.replace("dates", "outline").as_bytes()).unwrap();
    assert_eq!(
        l.discover(&roots, vec![base(), other], Policy::default(), || Ok(()))
            .err(),
        Some(Error::Manifest(Manifest::NameConflict((0, 0), (1, 0))))
    );
    assert_eq!(
        l.discover(&roots, vec![base()], Policy::default(), || Ok(()))
            .err(),
        Some(Error::Manifest(Manifest::PackageLimit))
    );
    assert_eq!(
        l.load(&ticket, Action::Preview, |_| Ok(())).unwrap().text(),
        "b".repeat(32768)
    );
}
#[test]
fn private_id_cannot_satisfy_dependency_or_silently_override_an_explicit_route() {
    let t = tempfile::tempdir().unwrap();
    fs::write(t.path().join("SKILL.md"), RAW).unwrap();
    let roots = [root(t.path())];
    let l = Library::new().unwrap();
    let p = l
        .discover(&roots, vec![], Policy::default(), || Ok(()))
        .unwrap();
    let id = &p.report().sources[0].revision.id;
    for (doc, error) in [
        (
            PEER.replace("dates", id),
            Manifest::NameConflict((0, 0), (1, 0)),
        ),
        (PEER.replace("peer", id), Manifest::DuplicateId(0, 1)),
        (
            PEER.replace(
                "\"resources\"",
                &format!("\"dependencies\":[\"{id}\"],\"resources\""),
            ),
            Manifest::Missing(0, 0),
        ),
    ] {
        let package = Package::builtin("room", doc.as_bytes()).unwrap();
        assert_eq!(
            l.discover(&roots, vec![package], Policy::default(), || Ok(()))
                .err(),
            Some(Error::Manifest(error))
        );
    }
    assert!(l.report().is_none());
}
#[test]
fn limits_on_roots_depth_and_global_budgets_are_checked_before_opening() {
    let tmp = tempfile::tempdir().unwrap();
    let paths: Vec<_> = (0..65).map(|n| tmp.path().join(n.to_string())).collect();
    let roots: Vec<_> = paths
        .iter()
        .map(|p| Root {
            required: false,
            ..root(p)
        })
        .collect();
    let l = Library::new().unwrap();
    let defaults = Policy::default();
    let scan = |n, policy| l.discover(&roots[..n], vec![], policy, || Ok(()));
    assert_eq!(
        scan(
            64,
            Policy {
                depth: 32,
                ..defaults
            }
        )
        .unwrap()
        .report()
        .roots
        .len(),
        64
    );
    assert_eq!(scan(65, defaults).err(), Some(Error::Configuration));
    for policy in [
        Policy {
            entries: 0,
            ..defaults
        },
        Policy {
            bytes: 0,
            ..defaults
        },
        Policy {
            matches: 0,
            ..defaults
        },
        Policy {
            entries: 4097,
            ..defaults
        },
        Policy {
            bytes: 8388609,
            ..defaults
        },
        Policy {
            matches: 65537,
            ..defaults
        },
        Policy {
            depth: 33,
            ..defaults
        },
    ] {
        assert_eq!(scan(1, policy).err(), Some(Error::Configuration));
    }
}
#[test]
fn refuse_special_files_and_never_include_paths_or_private_fragments_in_errors() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path().join("private_folder");
    fs::create_dir(&d).unwrap();
    let path = d.join("SKILL.md");
    let l = Library::new().unwrap();
    let scan = || {
        l.discover(&[root(&d)], vec![], Policy::default(), || Ok(()))
            .err()
            .unwrap()
    };
    // 套接字名有独立的长度上限。通过 PL05 已要求的 procfs 在原目录创建同一项，
    // 扫描与清理仍走实际路径，避免临时目录前缀决定能否构造夹具。
    use std::os::fd::AsRawFd;
    let dir = fs::File::open(&d).unwrap();
    let short = format!("/proc/self/fd/{}/SKILL.md", dir.as_raw_fd());
    let socket = std::os::unix::net::UnixListener::bind(short).unwrap();
    drop(dir);
    assert_eq!(scan(), Error::Root(0, Fault::Unsafe));
    drop(socket);
    fs::remove_file(&path).unwrap();
    for (desc, body) in [
        ("d".repeat(513), "private_text".into()),
        ("private_hint".into(), "a".repeat(32769)),
        ("private_hint".into(), "b".repeat(65536)),
        ("private_hint".into(), "private_text\u{2028}".into()),
        ("private_hint\u{2066}".into(), "private_text".into()),
    ] {
        file(&d, "secret-name", &desc, &body);
        let e = scan();
        assert_eq!(e, Error::Root(0, Fault::Invalid));
        for private in ["private_", "secret-name", "SKILL.md", d.to_str().unwrap()] {
            assert!(!format!("{e:?} {e}").contains(private));
        }
    }
}
