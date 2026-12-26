use loushang::harness::plugins::{
    Error as Old, Registry, Revision,
    assembly::{Error, Grant, Plan, Reject},
    manifest::{Candidate, Directory, Error as ManifestError, Source},
};
use std::fs;

const BASE: &str = r#"{"version":1,"id":"base","capabilities":[{"name":"catalog","operation":"read","description":"books"}]}"#;
const NOTES: &str = r#"{"version":1,"id":"notes","dependencies":["base"],"capabilities":[{"name":"find","operation":"read","description":"search"}]}"#;

fn registry() -> Registry {
    Registry::new(&["read", "write"]).unwrap()
}
fn builtin(label: &str, data: &str) -> Candidate {
    Candidate::builtin(label, data.as_bytes()).unwrap()
}
fn selection() -> Vec<Candidate> {
    vec![builtin("desk", NOTES), builtin("books", BASE)]
}
fn read(plan: &Plan, index: usize) -> Grant {
    let item = &plan.selected()[index];
    plan.grant(item.source(), item.revision(), &["read"])
        .unwrap()
}
fn approved(r: &Registry) -> (Plan, Vec<Grant>) {
    let plan = r.prepare(selection()).unwrap();
    let grants = vec![read(&plan, 1), read(&plan, 0)];
    (plan, grants)
}
fn running() -> Registry {
    let mut r = registry();
    let (plan, grants) = approved(&r);
    r.publish(plan, grants, |_| Ok(())).unwrap();
    r
}

#[test]
fn legacy_install_rejects_position_forms_for_memory_and_files() {
    let mut r = registry();
    let initial = r.generation().to_owned();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.json");
    for input in [
        r#"[1,"library",[],[["lookup","Get a book","read"]]]"#,
        r#"{"version":1,"id":"library","capabilities":[["lookup","Get a book","read"]]}"#,
    ] {
        fs::write(&file, input).unwrap();
        assert_eq!(r.install(input), Err(Old::Invalid));
        assert_eq!(r.install_file(&file), Err(Old::Invalid));
        assert_eq!(
            Candidate::builtin("a", input.as_bytes()).err(),
            Some(ManifestError::Schema)
        );
        assert_eq!(r.generation(), initial);
    }
    fs::write(&file, BASE).unwrap();
    assert_eq!(
        &r.install_file(&file).unwrap(),
        builtin("books", BASE).revision()
    );
}

#[test]
fn inspected_local_package_is_used_even_if_changed_before_publication() {
    let mut r = registry();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("reading.json");
    fs::write(&file, NOTES).unwrap();
    let candidate = Directory::open(dir.path())
        .unwrap()
        .inspect("reading.json")
        .unwrap();
    let revision = candidate.revision().clone();
    let plan = r
        .prepare(vec![candidate, builtin("library", BASE)])
        .unwrap();
    fs::write(&file, NOTES.replace("read", "write")).unwrap();
    let grants = vec![read(&plan, 0), read(&plan, 1)];
    let mut calls = 0;
    r.publish(plan, grants, |ordered| {
        calls += 1;
        assert_eq!(ordered[0].revision().id, "base");
        assert_eq!(ordered[1].revision(), &revision);
        Ok(())
    })
    .unwrap();
    assert_eq!(calls, 1);
    assert_eq!(r.resolve(&r.bind("find").unwrap()), Ok("read"));
    let mounted = r.composition().unwrap();
    assert_eq!(mounted[0].revision(), &revision);
    assert!(matches!(mounted[0].source(),Source::Local{name,..} if name=="reading.json"));
    let changed = Directory::open(dir.path())
        .unwrap()
        .inspect("reading.json")
        .unwrap();
    let update = r.prepare(vec![changed, builtin("library", BASE)]).unwrap();
    assert_eq!(
        update
            .grant(mounted[0].source(), &revision, &["write"])
            .err(),
        Some(Error::Denied)
    );
}

#[test]
fn grants_are_exact_for_operations_source_and_revision() {
    let r = registry();
    let data = r#"{"version":1,"id":"editor","capabilities":[{"name":"show","operation":"read","description":"view"},{"name":"list","operation":"read","description":"all"},{"name":"append","operation":"write","description":"edit"}]}"#;
    let plan = r.prepare(vec![builtin("one", data)]).unwrap();
    let item = &plan.selected()[0];
    let rev = item.revision();
    for ops in [
        &[][..],
        &["read"],
        &["write"],
        &["read", "write", "read"],
        &["read", "write", "verify"],
    ] {
        assert_eq!(
            plan.grant(item.source(), rev, ops).err(),
            Some(Error::Denied)
        );
    }
    let same = builtin("different", data);
    assert_eq!(same.revision(), rev);
    assert_eq!(
        plan.grant(same.source(), rev, &["read", "write"]).err(),
        Some(Error::Denied)
    );
    let wrong = Revision {
        id: "other".into(),
        digest: rev.digest.clone(),
    };
    assert_eq!(
        plan.grant(item.source(), &wrong, &["read", "write"]).err(),
        Some(Error::Denied)
    );
    assert!(plan.grant(item.source(), rev, &["write", "read"]).is_ok());
}

#[test]
fn no_automatic_grants_duplicates_or_attempt_reuse() {
    let mut r = running();
    let h = r.bind("find").unwrap();
    let epoch = r.generation().to_owned();
    for kind in 0..4 {
        let p = r.prepare(selection()).unwrap();
        let grants = match kind {
            0 => vec![read(&p, 0)],
            1 => vec![read(&p, 0), read(&p, 0)],
            2 => approved(&r).1,
            _ => vec![read(&p, 0), read(&p, 1), read(&p, 0)],
        };
        assert_eq!(
            r.publish(p, grants, |_| panic!("invalid grants reached product")),
            Err(Error::Denied)
        );
        assert_eq!(r.generation(), epoch);
        assert_eq!(r.resolve(&h), Ok("read"));
    }
}

#[test]
fn failed_or_cancelled_reloads_preserve_the_entire_live_set() {
    let mut r = running();
    let h = r.bind("find").unwrap();
    let epoch = r.generation().to_owned();
    let (next, grants) = approved(&r);
    assert_eq!(
        r.prepare(vec![builtin("desk", NOTES)]).err(),
        Some(ManifestError::Missing(0, 0))
    );
    assert_eq!(
        r.prepare(vec![
            builtin("desk", &NOTES.replace("find", "catalog")),
            builtin("books", BASE)
        ])
        .err(),
        Some(ManifestError::NameConflict((0, 0), (1, 0)))
    );
    for reason in [Reject::Product, Reject::Budget, Reject::Cancelled] {
        let p = r
            .prepare(vec![builtin("books", &BASE.replace("catalog", "other"))])
            .unwrap();
        let g = read(&p, 0);
        assert_eq!(
            r.publish(p, vec![g], |_| Err(reason)),
            Err(Error::Rejected(reason))
        );
        assert_eq!(r.resolve(&h), Ok("read"));
        assert_eq!(r.active().count(), 2);
        assert!(r.bind("other").is_err());
        assert_eq!(r.generation(), epoch);
        assert_eq!(r.composition().unwrap()[0].revision().id, "notes");
    }
    r.publish(next, grants, |_| Ok(())).unwrap();
    assert_ne!(r.generation(), epoch);
    assert_eq!(r.resolve(&h), Err(Old::Stale));
}

#[test]
fn changing_a_dependency_retires_even_unchanged_dependents() {
    let mut r = running();
    let h = r.bind("find").unwrap();
    let base = r.bind("catalog").unwrap();
    let old = approved(&r).1;
    let update = || {
        vec![
            builtin("desk", NOTES),
            builtin("books", &BASE.replace("books", "new books")),
        ]
    };
    let p = r.prepare(update()).unwrap();
    let rejected = vec![read(&p, 1), old.into_iter().last().unwrap()];
    assert_eq!(r.publish(p, rejected, |_| Ok(())), Err(Error::Denied));
    let p = r.prepare(update()).unwrap();
    let grants = vec![read(&p, 0), read(&p, 1)];
    r.publish(p, grants, |_| Ok(())).unwrap();
    assert_eq!(r.resolve(&h), Err(Old::Stale));
    assert_eq!(r.resolve(&base), Err(Old::Stale));
    assert_eq!(r.resolve(&r.bind("find").unwrap()), Ok("read"));
    assert_eq!(
        r.composition().unwrap()[1].contributions()[0].description,
        "new books"
    );
}

#[test]
fn cross_session_stale_policy_and_losing_race_cannot_publish() {
    let mut r = running();
    let mut other = registry();
    let (p, g) = approved(&r);
    assert_eq!(other.publish(p, g, |_| panic!()), Err(Error::Stale));
    assert!(other.composition().is_none());
    let h = r.bind("find").unwrap();
    let (p, g) = approved(&r);
    r.invalidate_plans();
    assert_eq!(r.publish(p, g, |_| panic!()), Err(Error::Stale));
    assert_eq!(r.resolve(&h), Ok("read"));
    let (p, g) = approved(&r);
    let (winner, grants) = approved(&r);
    r.publish(winner, grants, |_| Ok(())).unwrap();
    assert_eq!(r.publish(p, g, |_| panic!()), Err(Error::Stale));
    assert_eq!(r.resolve(&h), Err(Old::Stale));
    let (p, g) = approved(&r);
    drop(r);
    assert_eq!(registry().publish(p, g, |_| panic!()), Err(Error::Stale));
}

#[test]
fn every_legacy_change_invalidates_pending_plans_even_when_undone() {
    let mut r = registry();
    let initial = r.prepare(vec![]).unwrap();
    let first = r.prepare(vec![]).unwrap();
    let rev = r.install(BASE).unwrap();
    assert_eq!(r.publish(first, vec![], |_| panic!()), Err(Error::Stale));
    let second = r.prepare(vec![]).unwrap();
    r.enable(&rev, &["read"]).unwrap();
    assert_eq!(r.publish(second, vec![], |_| panic!()), Err(Error::Stale));
    let third = r.prepare(vec![]).unwrap();
    r.disable(&rev).unwrap();
    assert_eq!(r.publish(third, vec![], |_| panic!()), Err(Error::Stale));
    let fourth = r.prepare(vec![]).unwrap();
    r.remove(&rev).unwrap();
    for old in [initial, fourth] {
        assert_eq!(r.publish(old, vec![], |_| panic!()), Err(Error::Stale));
    }
}

#[test]
fn migration_seals_all_legacy_mutations_and_empty_publication_releases_registrations() {
    let mut r = registry();
    let rev = r.install(BASE).unwrap();
    let inactive = r.install(NOTES).unwrap();
    r.enable(&rev, &["read"]).unwrap();
    let handle = r.bind("catalog").unwrap();
    let p = r.prepare(vec![]).unwrap();
    assert_eq!(
        p.replaced(),
        [(rev.clone(), true), (inactive.clone(), false)]
    );
    assert_eq!(
        r.publish(p, vec![], |_| Err(Reject::Product)),
        Err(Error::Rejected(Reject::Product))
    );
    assert!(r.composition().is_none());
    assert_eq!(r.resolve(&handle), Ok("read"));
    r.enable(&inactive, &["read"]).unwrap();
    let (p, g) = approved(&r);
    r.publish(p, g, |_| Ok(())).unwrap();
    assert_eq!(r.resolve(&handle), Err(Old::Stale));
    assert_eq!(r.disable(&inactive), Err(Old::Denied));
    let h = r.bind("find").unwrap();
    let p = r.prepare(vec![]).unwrap();
    r.publish(p, vec![], |ordered| {
        assert!(ordered.is_empty());
        Ok(())
    })
    .unwrap();
    assert_eq!(r.active().count(), 0);
    assert!(r.composition().unwrap().is_empty());
    assert_eq!(r.resolve(&h), Err(Old::Stale));
    assert_eq!(r.inspect(&inactive).err(), Some(Old::Stale));
    assert_eq!(r.dependencies(&rev).err(), Some(Old::Stale));
    assert_eq!(r.bind("find").err(), Some(Old::Inactive));
    assert_eq!(r.install_file("/not/a/real/file"), Err(Old::Denied));
    assert_eq!(r.install(BASE), Err(Old::Denied));
    assert_eq!(r.remove(&rev), Err(Old::Denied));
    assert_eq!(r.enable(&rev, &["read"]), Err(Old::Denied));
    assert_eq!(r.disable(&rev), Err(Old::Denied));
}

#[test]
fn host_budget_includes_builtins_and_rejects_the_first_excess_tool() {
    let mut r = registry();
    let proposed = |n: usize| {
        let mut group = Vec::new();
        for k in 0..n.div_ceil(32) {
            let id = format!("pack{k}");
            let caps = (k * 32..(k * 32 + 32).min(n))
                .map(|i| {
                    serde_json::json!({
                        "name":format!("query{i}"),"description":"search","operation":"read"
                    })
                })
                .collect::<Vec<_>>();
            let text = serde_json::json!({"version":1,"id":id,"capabilities":caps}).to_string();
            group.push(builtin(&id, &text));
        }
        group
    };
    let product = |ordered: &[&Candidate]| {
        let total = 3 + ordered
            .iter()
            .map(|p| p.contributions().len())
            .sum::<usize>();
        if total > 128 {
            Err(Reject::Budget)
        } else {
            Ok(())
        }
    };
    let p = r.prepare(proposed(125)).unwrap();
    let g = (0..4).map(|i| read(&p, i)).collect();
    r.publish(p, g, product).unwrap();
    let h = r.bind("query124").unwrap();
    let p = r.prepare(proposed(126)).unwrap();
    let g = (0..4).map(|i| read(&p, i)).collect();
    assert_eq!(
        r.publish(p, g, product),
        Err(Error::Rejected(Reject::Budget))
    );
    assert_eq!(r.active().count(), 125);
    assert_eq!(r.resolve(&h), Ok("read"));
    assert_eq!(r.bind("query125").err(), Some(Old::Inactive));
}

#[test]
fn first_empty_publish_seals_every_legacy_writer_before_io() {
    let mut r = registry();
    let p = r.prepare(vec![]).unwrap();
    r.publish(p, vec![], |items| {
        assert!(items.is_empty());
        Ok(())
    })
    .unwrap();
    assert!(r.composition().unwrap().is_empty());
    let state = r.generation().to_owned();
    let item = builtin("books", BASE);
    assert_eq!(r.install_file("/absent/not-read.json"), Err(Old::Denied));
    assert_eq!(r.install(BASE), Err(Old::Denied));
    assert_eq!(r.enable(item.revision(), &[]), Err(Old::Denied));
    assert_eq!(r.disable(item.revision()), Err(Old::Denied));
    assert_eq!(r.remove(item.revision()), Err(Old::Denied));
    assert_eq!(r.generation(), state);
}

#[test]
fn rejected_removal_preserves_all_grants_and_bindings() {
    let mut r = running();
    let state = r.generation().to_owned();
    let base = r.bind("catalog").unwrap();
    let notes = r.bind("find").unwrap();
    let p = r.prepare(vec![]).unwrap();
    assert_eq!(
        r.publish(p, vec![], |_| Err(Reject::Cancelled)),
        Err(Error::Rejected(Reject::Cancelled))
    );
    assert_eq!(r.generation(), state);
    assert_eq!(r.active().count(), 2);
    assert_eq!(r.resolve(&base), Ok("read"));
    assert_eq!(r.resolve(&notes), Ok("read"));
    let retain = r.prepare(vec![builtin("books", BASE)]).unwrap();
    let grant = read(&retain, 0);
    r.publish(retain, vec![grant], |_| Ok(())).unwrap();
    assert_eq!(r.resolve(&base), Err(Old::Stale));
    assert_eq!(r.resolve(&notes), Err(Old::Stale));
    assert_eq!(r.bind("find").err(), Some(Old::Inactive));
    assert_eq!(r.resolve(&r.bind("catalog").unwrap()), Ok("read"));
}

#[test]
fn identical_content_in_a_different_directory_needs_new_source_approval() {
    let mut r = registry();
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let package = |root: &tempfile::TempDir| {
        fs::write(root.path().join("books.json"), BASE).unwrap();
        Directory::open(root.path())
            .unwrap()
            .inspect("books.json")
            .unwrap()
    };
    let p = r.prepare(vec![package(&first)]).unwrap();
    let grant = read(&p, 0);
    r.publish(p, vec![grant], |_| Ok(())).unwrap();
    let h = r.bind("catalog").unwrap();
    let current = &r.composition().unwrap()[0];
    let original = current.revision().clone();
    let replacement = package(&second);
    assert_eq!(replacement.revision(), &original);
    assert_ne!(replacement.source(), current.source());
    let plan = r.prepare(vec![replacement]).unwrap();
    assert_eq!(
        plan.grant(current.source(), &original, &["read"]).err(),
        Some(Error::Denied)
    );
    assert_eq!(r.resolve(&h), Ok("read"));
    let grant = read(&plan, 0);
    r.publish(plan, vec![grant], |_| Ok(())).unwrap();
    assert_eq!(r.resolve(&h), Err(Old::Stale));
    assert_eq!(r.inspect(&original).unwrap().len(), 1);
    assert_eq!(
        r.composition().unwrap()[0].source(),
        package(&second).source()
    );
}

#[test]
fn unsuccessful_legacy_mutations_leave_a_prepared_plan_valid() {
    let mut r = registry();
    let rev = r.install(BASE).unwrap();
    let (p, g) = approved(&r);
    let state = r.generation().to_owned();
    assert_eq!(r.install(BASE), Err(Old::Conflict));
    assert_eq!(r.enable(&rev, &["write"]), Err(Old::Denied));
    assert_eq!(r.disable(&rev), Err(Old::Inactive));
    assert_eq!(r.remove(builtin("desk", NOTES).revision()), Err(Old::Stale));
    assert_eq!(r.generation(), state);
    r.publish(p, g, |_| Ok(())).unwrap();
    assert_eq!(r.active().count(), 2);
}

#[test]
fn two_maximum_groups_can_replace_each_other_without_shared_capacity() {
    // 64 个包各占 65,536 字节、32 项贡献。每个包依赖前面最多 16 个包。
    let group =
        |version: &str| {
            (0usize..64)
                .rev()
                .map(|k| {
                    let id = format!("p{k:02}");
                    let deps = (k.saturating_sub(16)..k)
                        .map(|d| format!("p{d:02}"))
                        .collect::<Vec<_>>();
                    let caps=(0..32).map(|j|serde_json::json!({
                "name":format!("query_{k}_{j}"),"operation":"read","description":version
            })).collect::<Vec<_>>();
                    let mut input = serde_json::to_vec(&serde_json::json!({
                        "version":1,"id":id,"dependencies":deps,"capabilities":caps
                    }))
                    .unwrap();
                    input.resize(65_536, b' ');
                    Candidate::builtin(&id, &input).unwrap()
                })
                .collect::<Vec<_>>()
        };
    let mut r = registry();
    let mut old = None;
    for version in ["first", "second"] {
        let p = r.prepare(group(version)).unwrap();
        let g = (0..64).map(|i| read(&p, i)).collect();
        r.publish(p, g, |items| {
            assert_eq!(items.len(), 64);
            for (i, item) in items.iter().enumerate() {
                assert_eq!(item.revision().id, format!("p{i:02}"));
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(r.active().count(), 2048);
        assert!(r.active().all(|(_, c)| c.description == version));
        if let Some(h) = old.take() {
            assert_eq!(r.resolve(&h), Err(Old::Stale));
        }
        old = Some(r.bind("query_63_31").unwrap());
    }
}
