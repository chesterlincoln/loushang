use loushang::harness::plugins::{
    assembly::Reject,
    instances::{Error, Phase},
    manifest::{Directory, Error as Manifest, Source},
    resources::{Action, Catalog, Kind, Package, Request},
};
use sha2::{Digest, Sha256};

const BASE: &[u8] = include_bytes!("../data/resources/base.json");
const DESK: &[u8] = include_bytes!("../data/resources/desk.json");
const PEER: &[u8] = include_bytes!("../data/resources/peer.json");

fn directory() -> (tempfile::TempDir, Directory) {
    let root = tempfile::tempdir().unwrap();
    for (name, bytes) in [("desk.json", DESK), ("peer.json", PEER)] {
        std::fs::write(root.path().join(name), bytes).unwrap();
    }
    let dir = Directory::open(root.path()).unwrap();
    (root, dir)
}

// 独立核准夹具的原件、根和种类。每次发布都重新准备整组。
fn publish(c: &mut Catalog, dir: &Directory) {
    let base = Package::builtin("room", BASE).unwrap();
    let desk = Package::local(dir, "desk.json").unwrap();
    let peer = Package::local(dir, "peer.json").unwrap();
    let plan = c
        .prepare(vec![
            Package::local(dir, "desk.json").unwrap(),
            Package::local(dir, "peer.json").unwrap(),
            Package::builtin("room", BASE).unwrap(),
        ])
        .unwrap();
    let kinds = &[Kind::Prompt, Kind::Skill];
    let grants = vec![
        plan.grant(&base.info().source, &base.info().revision, kinds)
            .unwrap(),
        plan.grant(
            &desk.info().source,
            &Package::builtin("known", DESK).unwrap().info().revision,
            kinds,
        )
        .unwrap(),
        plan.grant(
            &peer.info().source,
            &Package::builtin("known", PEER).unwrap().info().revision,
            &[Kind::Skill],
        )
        .unwrap(),
    ];
    c.replace(plan, grants, |_, group| {
        assert_eq!(group[0].dependencies, ["base"]);
        assert_eq!(group[1].revision.id, "peer");
        assert_eq!(group[2].revision.id, "base");
        Ok(())
    })
    .unwrap();
}
#[test]
fn approval_and_receipt_match_each_of_five_documents() {
    let (_root, dir) = directory();
    let mut c = Catalog::new().unwrap();
    publish(&mut c, &dir);
    let generation = c.generation().to_owned();
    let sources = [
        Package::builtin("room", BASE).unwrap(),
        Package::local(&dir, "desk.json").unwrap(),
        Package::local(&dir, "peer.json").unwrap(),
    ];
    for (index, id, raw, name, kind, text) in [
        (0, "base", BASE, "outline", Kind::Prompt, "按章节整理证据。"),
        (0, "base", BASE, "locate", Kind::Skill, "定位版本和页码。"),
        (
            1,
            "desk",
            DESK,
            "cite",
            Kind::Skill,
            "逐段核对原文。\n缺页时标记待核。",
        ),
        (
            1,
            "desk",
            DESK,
            "format",
            Kind::Prompt,
            "按书名、版本、页码列出引文。",
        ),
        (
            2,
            "peer",
            PEER,
            "dates",
            Kind::Skill,
            "区分出版年和重印年。",
        ),
    ] {
        let ticket = c.bind(kind, name).unwrap();
        let source = &sources[index].info().source;
        match source {
            Source::Builtin(label) => assert_eq!(label, "room"),
            Source::Local { name, .. } => assert_eq!(name, &format!("{id}.json")),
        }
        for action in [Action::PrepareInput, Action::Preview] {
            let verify = |r: Request<'_>| {
                assert_eq!(r.generation, generation);
                assert_eq!(r.action, action);
                assert_eq!(&r.package.source, source);
                assert_eq!(r.package.revision.id, id);
                assert_eq!(
                    r.package.revision.digest,
                    format!("{:x}", Sha256::digest(raw))
                );
                assert_eq!(r.item.name, name);
                assert_eq!(r.item.kind, kind);
                assert_eq!(r.item.bytes, text.len());
                assert_eq!(r.item.digest, format!("{:x}", Sha256::digest(text)));
            };
            let mut checked = false;
            let loaded = c
                .load(&ticket, action, |r| {
                    checked = true;
                    verify(r);
                    Ok(())
                })
                .unwrap();
            assert!(checked);
            verify(loaded.request());
            assert_eq!(loaded.text(), text);
        }
    }
}

#[test]
fn moving_identical_bytes_requires_new_selection_and_current_policy() {
    let (_one, before) = directory();
    let (_two, after) = directory();
    let mut c = Catalog::new().unwrap();
    publish(&mut c, &before);
    let old = c.bind(Kind::Skill, "dates").unwrap();
    let a = Package::local(&before, "peer.json").unwrap();
    let b = Package::local(&after, "peer.json").unwrap();
    assert_ne!(a.info().source, b.info().source);
    assert_eq!(a.info().revision, b.info().revision);
    publish(&mut c, &after);
    assert_eq!(
        c.load(&old, Action::Preview, |_| panic!()).err(),
        Some(Error::Stale)
    );
    let ticket = c.bind(Kind::Skill, "dates").unwrap();
    for reason in [Reject::Budget, Reject::Cancelled] {
        let result = c.load(&ticket, Action::Preview, |r| {
            assert_eq!(r.package.source, b.info().source);
            Err(reason)
        });
        assert_eq!(result.err(), Some(Error::Rejected(reason)));
    }
    let loaded = c.load(&ticket, Action::PrepareInput, |_| Ok(())).unwrap();
    assert_eq!(loaded.request().package.source, b.info().source);
    assert_eq!(loaded.text(), "区分出版年和重印年。");
}

#[test]
fn reserved_names_are_rejected_during_group_preparation() {
    let c = Catalog::new().unwrap();
    for name in ["prompt", "skill"] {
        let raw = std::str::from_utf8(PEER).unwrap().replace("dates", name);
        let p = Package::builtin("home", raw.as_bytes()).unwrap();
        assert_eq!(c.prepare(vec![p]).err(), Some(Manifest::ReservedName(0, 0)));
    }
}

// 64 包按逆依赖顺序输入。每包压至原件上限并包含两段接近满额的多行正文。
fn full_group(tag: &str) -> Vec<Package> {
    (0..64).rev().map(|i|{
        let mut raw=serde_json::to_vec(&serde_json::json!({
            "id":format!("p{i}"),"resource_version":1,
            "dependencies": if i>0 {vec![format!("p{}",i-1)]} else {vec![]},
            "resources":[
                {"name":format!("a{i}"),"description":"first","kind":"skill","text":"x".repeat(32768)},
                {"name":format!("b{i}"),"description":"last","kind":"prompt","text":format!("{tag}\n{}", "y".repeat(32400))}
            ]
        })).unwrap();
        assert!(raw.len()<=65536);
        raw.resize(65536,b' ');
        Package::builtin(&format!("source{i}"),&raw).unwrap()
    }).collect()
}

#[test]
fn maximum_group_keeps_the_prior_revision_until_final_acceptance() {
    let mut c = Catalog::new().unwrap();
    let mut last = None;
    for (tag, cancel) in [("old", false), ("next", true), ("new", false)] {
        let plan = c.prepare(full_group(tag)).unwrap();
        let grants = plan
            .selected()
            .iter()
            .map(|p| {
                plan.grant(&p.source, &p.revision, &[Kind::Prompt, Kind::Skill])
                    .unwrap()
            })
            .collect();
        let replaced = c.replace(plan, grants, |phase, items| {
            assert_eq!(items.len(), 64);
            assert_eq!(items[0].revision.id, "p63");
            assert_eq!(items[63].revision.id, "p0");
            if cancel && phase == Phase::Commit {
                Err(Reject::Cancelled)
            } else {
                Ok(())
            }
        });
        if cancel {
            assert_eq!(
                replaced,
                Err(Error::Assembly(
                    loushang::harness::plugins::assembly::Error::Rejected(Reject::Cancelled)
                ))
            );
        } else {
            replaced.unwrap();
            if let Some(old) = last.take() {
                assert_eq!(
                    c.load(&old, Action::Preview, |_| panic!()).err(),
                    Some(Error::Stale)
                );
            }
            last = Some(c.bind(Kind::Prompt, "b63").unwrap());
        }
        let value = c
            .load(last.as_ref().unwrap(), Action::Preview, |_| Ok(()))
            .unwrap();
        assert_eq!(value.request().package.revision.id, "p63");
        let active = if cancel { "old" } else { tag };
        assert_eq!(value.text(), format!("{active}\n{}", "y".repeat(32400)));
    }
}
