use loushang::harness::plugins::{
    Error as PluginError, Registry,
    assembly::{self, Grant, Reject},
    instances::{Error, Phase},
    manifest::{Candidate, Directory, Error as Manifest, Source},
    resources::{Action::*, Catalog, Kind::*, Package, Plan},
};
use std::fs;

const BASE: &[u8] = include_bytes!("../data/resources/base.json");
const DESK: &[u8] = include_bytes!("../data/resources/desk.json");
const PEER: &[u8] = include_bytes!("../data/resources/peer.json");

fn base() -> Package {
    Package::builtin("room", BASE).unwrap()
}
fn files() -> (tempfile::TempDir, Directory) {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("desk.json"), DESK).unwrap();
    fs::write(root.path().join("peer.json"), PEER).unwrap();
    let dir = Directory::open(root.path()).unwrap();
    (root, dir)
}
fn selected(dir: &Directory) -> Vec<Package> {
    vec![
        Package::local(dir, "desk.json").unwrap(),
        Package::local(dir, "peer.json").unwrap(),
        base(),
    ]
}
// 模拟在受控夹具中获准的三个包，仅用于测试其后的行为。
fn approved(plan: &Plan) -> Vec<Grant> {
    plan.selected()
        .iter()
        .map(|p| {
            let kinds = match p.revision.id.as_str() {
                "desk" | "base" => &[Skill, Prompt][..],
                "peer" => &[Skill][..],
                _ => panic!(),
            };
            plan.grant(&p.source, &p.revision, kinds).unwrap()
        })
        .collect()
}
fn publish(catalog: &mut Catalog, packages: Vec<Package>) {
    let plan = catalog.prepare(packages).unwrap();
    let grants = approved(&plan);
    catalog.replace(plan, grants, |_, _| Ok(())).unwrap();
}
fn simple(text: &str) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({"resource_version":1,"id":"p","resources":[{"kind":"skill","name":"sample","description":"choose","text":text}]})).unwrap()
}
#[test]
fn local_selection_is_frozen_before_activation_and_returned_with_evidence() {
    let (root, dir) = files();
    let packages = selected(&dir);
    let info = packages[0].info();
    assert!(matches!(&info.source, Source::Local{name,..} if name=="desk.json"));
    assert_eq!(info.revision.id, "desk");
    assert_eq!(
        info.revision.digest,
        "79811ef69546491d7a6ed613dadd555f2703d0b2d5ed04c9d0d59d45295b78a7"
    );
    assert_eq!(info.dependencies, ["base"]);
    let item = &info.items[0];
    assert_eq!(item.kind, Skill);
    assert_eq!(item.description, "核对引文");
    assert_eq!(item.bytes, 46);
    assert_eq!(
        item.digest,
        "699b0905c688e4fcb1d1095ff39b7fd4633fc12c69bbbcc9f8bf400389fa27f9"
    );
    fs::write(root.path().join("desk.json"), b"changed").unwrap();
    drop(dir);
    drop(root);
    let mut c = Catalog::new().unwrap();
    assert!(c.list().is_empty());
    publish(&mut c, packages);
    let generation = c.generation().to_owned();
    assert_eq!(c.list().len(), 3);
    assert_eq!(c.list()[2].source, Source::Builtin("room".into()));
    for (kind, name, expected) in [
        (Skill, "cite", "逐段核对原文。\n缺页时标记待核。"),
        (Prompt, "format", "按书名、版本、页码列出引文。"),
        (Skill, "dates", "区分出版年和重印年。"),
        (Prompt, "outline", "按章节整理证据。"),
        (Skill, "locate", "定位版本和页码。"),
    ] {
        let ticket = c.bind(kind, name).unwrap();
        let loaded = c
            .load(&ticket, PrepareInput, |r| {
                assert_eq!(r.generation, generation);
                assert_eq!(r.action, PrepareInput);
                assert_eq!(r.item.name, name);
                assert_eq!(r.item.kind, kind);
                Ok(())
            })
            .unwrap();
        assert_eq!(loaded.text(), expected);
        assert_eq!(loaded.request().item.bytes, expected.len());
        assert_eq!(loaded.request().generation, generation);
        if name == "cite" {
            assert_eq!(loaded.request().package.revision.id, "desk");
            assert_eq!(
                loaded.request().item.digest,
                "699b0905c688e4fcb1d1095ff39b7fd4633fc12c69bbbcc9f8bf400389fa27f9"
            );
        }
    }
}
#[test]
fn preview_is_not_a_grant_to_prepare_or_repeat() {
    let (_root, dir) = files();
    let mut c = Catalog::new().unwrap();
    publish(&mut c, selected(&dir));
    assert_eq!(c.bind(Prompt, "cite").err(), Some(PluginError::Inactive));
    assert_eq!(c.bind(Skill, "missing").err(), Some(PluginError::Inactive));
    let t = c.bind(Skill, "cite").unwrap();
    let mut calls = 0;
    for action in [Preview, PrepareInput, Preview] {
        let read = c.load(&t, action, |r| {
            calls += 1;
            assert_eq!(r.action, action);
            assert_eq!(r.package.revision.id, "desk");
            if calls == 1 && r.action == Preview {
                Ok(())
            } else {
                Err(Reject::Product)
            }
        });
        if calls == 1 {
            assert_eq!(read.unwrap().request().action, Preview);
        } else {
            assert_eq!(read.err(), Some(Error::Rejected(Reject::Product)));
        }
    }
    assert_eq!(calls, 3);
}
#[test]
fn identical_bytes_elsewhere_wrong_kind_or_other_attempt_cannot_authorize() {
    let (_root, dir) = files();
    let (_other, dir2) = files();
    let mut c = Catalog::new().unwrap();
    let plan = c.prepare(selected(&dir)).unwrap();
    let other = Package::local(&dir2, "desk.json").unwrap();
    let desk = &plan.selected()[0];
    assert_eq!(other.info().revision, desk.revision);
    for (source, revision, kinds) in [
        (&other.info().source, &desk.revision, &[Prompt, Skill][..]),
        (&desk.source, &desk.revision, &[Prompt]),
        (&desk.source, &desk.revision, &[Skill, Skill]),
        (&desk.source, &plan.selected()[2].revision, &[Skill, Prompt]),
        (
            &plan.selected()[1].source,
            &plan.selected()[1].revision,
            &[Prompt, Skill],
        ),
    ] {
        assert_eq!(
            plan.grant(source, revision, kinds).err(),
            Some(assembly::Error::Denied)
        );
    }
    let wrong = approved(&c.prepare(selected(&dir)).unwrap());
    assert_eq!(
        c.replace(plan, wrong, |_, _| panic!()),
        Err(Error::Assembly(assembly::Error::Denied))
    );
    let partial = c.prepare(selected(&dir)).unwrap();
    let mut approvals = approved(&partial);
    approvals.pop();
    assert_eq!(
        c.replace(partial, approvals, |_, _| panic!()),
        Err(Error::Assembly(assembly::Error::Denied))
    );
    assert!(c.list().is_empty());
}
#[test]
fn failed_refresh_keeps_peers_and_old_selection_then_a_partial_update_retires_all_handles() {
    let (root, dir) = files();
    let mut c = Catalog::new().unwrap();
    publish(&mut c, selected(&dir));
    let before = c.generation().to_owned();
    let cite = c.bind(Skill, "cite").unwrap();
    let dates = c.bind(Skill, "dates").unwrap();
    let broken = root.path().join("desk.json");
    fs::write(&broken, b"{").unwrap();
    assert!(matches!(
        Package::local(&dir, "desk.json"),
        Err(Manifest::Json(_))
    ));
    let update = std::str::from_utf8(DESK)
        .unwrap()
        .replace("逐段核对原文。", "检查引号。");
    fs::write(&broken, update).unwrap();
    let plan = c.prepare(selected(&dir)).unwrap();
    let grants = approved(&plan);
    let mut phases = vec![];
    assert_eq!(
        c.replace(plan, grants, |phase, group| {
            phases.push(phase);
            assert_eq!(group[0].revision.id, "desk");
            if phase == Phase::Commit {
                Err(Reject::Cancelled)
            } else {
                Ok(())
            }
        }),
        Err(Error::Assembly(assembly::Error::Rejected(
            Reject::Cancelled
        )))
    );
    assert_eq!(phases, [Phase::Start, Phase::Commit]);
    assert_eq!(before, c.generation());
    assert_eq!(
        c.load(&cite, Preview, |_| Ok(())).unwrap().text(),
        "逐段核对原文。\n缺页时标记待核。"
    );
    assert_eq!(
        c.load(&dates, Preview, |_| Ok(())).unwrap().text(),
        "区分出版年和重印年。"
    );
    publish(&mut c, selected(&dir));
    assert_ne!(before, c.generation());
    for old in [&cite, &dates] {
        assert_eq!(c.load(old, Preview, |_| panic!()).err(), Some(Error::Stale));
    }
    let new = c.bind(Skill, "cite").unwrap();
    assert_eq!(
        c.load(&new, Preview, |_| Ok(())).unwrap().text(),
        "检查引号。\n缺页时标记待核。"
    );
    publish(&mut c, vec![Package::local(&dir, "peer.json").unwrap()]);
    assert_eq!(
        c.load(&new, Preview, |_| panic!()).err(),
        Some(Error::Stale)
    );
    let active = c.bind(Skill, "dates").unwrap();
    assert_eq!(
        c.load(&active, Preview, |_| Ok(())).unwrap().text(),
        "区分出版年和重印年。"
    );
}
#[test]
fn no_cross_target_rebinding_or_revival_after_revoke_unload_or_reopen() {
    let mut a = Catalog::new().unwrap();
    let mut b = Catalog::new().unwrap();
    publish(&mut a, vec![base()]);
    publish(&mut b, vec![base()]);
    let t = a.bind(Prompt, "outline").unwrap();
    assert_eq!(b.load(&t, Preview, |_| panic!()).err(), Some(Error::Stale));
    let p = a.prepare(vec![base()]).unwrap();
    let grants = approved(&p);
    assert_eq!(
        b.replace(p, grants, |_, _| panic!()),
        Err(Error::Assembly(assembly::Error::Stale))
    );
    publish(&mut a, vec![base()]);
    assert_eq!(a.load(&t, Preview, |_| panic!()).err(), Some(Error::Stale));
    let pending = a.prepare(vec![base()]).unwrap();
    let grants = approved(&pending);
    let mut last = a.bind(Prompt, "outline").unwrap();
    a.revoke();
    a.revoke();
    assert!(a.list().is_empty());
    assert_eq!(
        a.replace(pending, grants, |_, _| panic!()),
        Err(Error::Assembly(assembly::Error::Stale))
    );
    for _ in 0..2 {
        publish(&mut a, vec![base()]);
        assert_eq!(
            a.load(&last, Preview, |_| panic!()).err(),
            Some(Error::Stale)
        );
        last = a.bind(Prompt, "outline").unwrap();
        publish(&mut a, vec![]);
        assert_eq!(
            a.load(&last, Preview, |_| panic!()).err(),
            Some(Error::Stale)
        );
        a = Catalog::new().unwrap();
    }
    let current = b.bind(Prompt, "outline").unwrap();
    assert!(b.load(&current, Preview, |_| Ok(())).is_ok());
}
#[test]
fn no_fallback_on_conflict_or_missing_dependency() {
    let (_root, dir) = files();
    let mut c = Catalog::new().unwrap();
    publish(&mut c, vec![base()]);
    let t = c.bind(Prompt, "outline").unwrap();
    let conflicts = std::str::from_utf8(PEER)
        .unwrap()
        .replace("dates", "outline");
    assert_eq!(
        c.prepare(vec![
            base(),
            Package::builtin("dup", conflicts.as_bytes()).unwrap()
        ])
        .err(),
        Some(Manifest::NameConflict((0, 0), (1, 0)))
    );
    assert_eq!(
        c.prepare(vec![Package::local(&dir, "desk.json").unwrap()])
            .err(),
        Some(Manifest::Missing(0, 0))
    );
    assert!(c.load(&t, Preview, |_| Ok(())).is_ok());
}
#[test]
fn data_and_tools_are_disjoint_and_author_cannot_add_execution_policy() {
    assert!(Candidate::builtin("b", BASE).is_err());
    let mut tools = Registry::new(&["prompt", "skill"]).unwrap();
    assert_eq!(
        tools.install(std::str::from_utf8(BASE).unwrap()),
        Err(PluginError::Invalid)
    );
    let old=br#"{"version":1,"id":"b","capabilities":[{"name":"a","description":"ok","operation":"skill"}]}"#;
    assert!(Candidate::builtin("b", old).is_ok());
    assert!(Package::builtin("b", old).is_err());
    let original = String::from_utf8(simple("sample text")).unwrap();
    for invalid in [
        original.replace("\"p\"", "\"p\",\"execute\":true"),
        original.replace("\"skill\"", "\"command\""),
        original.replace("\"skill\"", "\"skill\",\"grant\":true"),
        original.replace("\"sample text\"", "\"hidden\",\"text\":\"other\""),
        original.replace("\"p\"", "\"p\",\"source\":\"trusted\""),
        original.replace("\"resource_version\":1", "\"resource_version\":1.0"),
        String::from(r#"[1,"p",[],[]]"#),
        String::from(
            r#"{"resource_version":1,"id":"p","resources":[["sample","skill","desc","text"]]}"#,
        ),
    ] {
        assert!(Package::builtin("local", invalid.as_bytes()).is_err());
    }
    assert_eq!(
        Package::builtin(
            "bad",
            &original
                .replace("\"resource_version\":1", "\"resource_version\":2")
                .into_bytes()
        )
        .err(),
        Some(Manifest::Version)
    );
}
#[test]
fn bounded_multiline_text_stays_literal() {
    for text in ["", " \n\t", "a\u{001b}", "b\u{202e}c", "a\r\n", "a\u{2066}"] {
        assert_eq!(
            Package::builtin("test", &simple(text)).err(),
            Some(Manifest::Schema)
        );
    }
    let text = format!(" \t{{path}} /run\n{} ", "读".repeat(10917));
    let text = format!("{text}{}", "x".repeat(32768 - text.len()));
    let ok = simple(&text);
    let package = Package::builtin("test", &ok).unwrap();
    assert_eq!(package.info().items[0].bytes, 32768);
    let mut c = Catalog::new().unwrap();
    let plan = c.prepare(vec![package]).unwrap();
    let p = &plan.selected()[0];
    let grant = plan.grant(&p.source, &p.revision, &[Skill]).unwrap();
    c.replace(plan, vec![grant], |_, _| Ok(())).unwrap();
    let t = c.bind(Skill, "sample").unwrap();
    assert_eq!(c.load(&t, Preview, |_| Ok(())).unwrap().text(), text);
    assert_eq!(
        Package::builtin("test", &simple(&(text + "x"))).err(),
        Some(Manifest::Schema)
    );
    let mut padded = ok;
    padded.resize(65536, b' ');
    assert!(Package::builtin("test", &padded).is_ok());
    padded.push(b' ');
    assert_eq!(
        Package::builtin("test", &padded).err(),
        Some(Manifest::Bytes)
    );
}
#[test]
fn local_package_reader_obeys_pinned_directory_and_single_link_checks() {
    let (root, dir) = files();
    let link = root.path().join("extra.json");
    fs::hard_link(root.path().join("desk.json"), &link).unwrap();
    assert_eq!(
        Package::local(&dir, "extra.json").err(),
        Some(Manifest::NotListed)
    );
    assert_eq!(
        Package::local(&dir, "desk.json").err(),
        Some(Manifest::UnsafeFile)
    );
    fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink("desk.json", &link).unwrap();
    let fresh = Directory::open(root.path()).unwrap();
    assert!(Package::local(&fresh, "extra.json").is_err());
    assert!(Package::local(&fresh, "../desk.json").is_err());
}

#[test]
fn the_same_source_cannot_reuse_a_revision_after_edit_or_retain_a_competing_plan() {
    let (root, dir) = files();
    let mut c = Catalog::new().unwrap();
    let old = Package::local(&dir, "desk.json").unwrap();
    let mut changed = DESK.to_vec();
    changed.push(b' ');
    fs::write(root.path().join("desk.json"), changed).unwrap();
    let new = c.prepare(selected(&dir)).unwrap();
    let now = &new.selected()[0];
    assert_eq!(now.source, old.info().source);
    assert_eq!(now.items[0].digest, old.info().items[0].digest);
    assert_ne!(now.revision, old.info().revision);
    assert_eq!(
        new.grant(&now.source, &old.info().revision, &[Skill, Prompt])
            .err(),
        Some(assembly::Error::Denied)
    );
    let grants = approved(&new);
    publish(&mut c, vec![base()]);
    assert_eq!(
        c.replace(new, grants, |_, _| panic!()),
        Err(Error::Assembly(assembly::Error::Stale))
    );
}
#[test]
fn policy_checks_boundaries_before_admitting_an_empty_or_maximal_group() {
    let mut c = Catalog::new().unwrap();
    publish(&mut c, vec![base()]);
    let active = c.bind(Skill, "locate").unwrap();
    let empty = c.prepare(vec![]).unwrap();
    assert_eq!(
        c.replace(empty, vec![], |phase, items| {
            assert_eq!(phase, Phase::Start);
            assert!(items.is_empty());
            Err(Reject::Budget)
        }),
        Err(Error::Assembly(assembly::Error::Rejected(Reject::Budget)))
    );
    assert!(c.load(&active, Preview, |_| Ok(())).is_ok());
    let resource = |n: usize| serde_json::json!({"name":format!("item{n}"),"description":"ok","kind":"skill","text":"sample"});
    let package = |count: usize| {
        serde_json::to_vec(&serde_json::json!({"resource_version":1,"id":"limit","resources":(0..count).map(resource).collect::<Vec<_>>()})).unwrap()
    };
    assert_eq!(
        Package::builtin("doc", &package(32))
            .unwrap()
            .info()
            .items
            .len(),
        32
    );
    for count in [0, 33] {
        assert_eq!(
            Package::builtin("doc", &package(count)).err(),
            Some(Manifest::Schema)
        );
    }
    assert_eq!(
        c.prepare((0..65).map(|_| base()).collect()).err(),
        Some(Manifest::PackageLimit)
    );
}
