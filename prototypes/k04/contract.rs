use loushang::composition::Error as Fault;
use loushang::{composition::*, harness::plugins::author::*};

fn book(id: &str, cap: &str, deps: &[&str]) -> Artifact {
    pack(
        Manifest {
            id: id.into(),
            release: 2,
            capabilities: vec![Capability {
                id: cap.into(),
                abi: 1,
                implementation: "query".into(),
            }],
            implementations: vec![Implementation {
                id: "query".into(),
                operation: "read".into(),
            }],
            resources: vec![],
            dependencies: deps
                .iter()
                .map(|id| Requirement {
                    id: id.to_string(),
                    abi: 1,
                })
                .collect(),
            permissions: vec!["read".into()],
        },
        &[],
    )
    .unwrap()
}

fn pick(artifact: &Artifact) -> Pick<'_> {
    Pick {
        artifact,
        origin: Origin::Local,
        layer: Layer::Workspace,
    }
}

// 测试夹具中以先前同版制品模拟审定记录。
fn allow(a: &Artifact) -> Permit<'_> {
    Permit {
        pin: a.pin(),
        origin: Origin::Local,
        layer: Layer::Workspace,
        capability: &a.manifest().capabilities[0].id,
        abi: 1,
        rank: None,
    }
}

fn slot<'a>(mode: Mode, permits: &'a [Permit<'a>]) -> Slot<'a> {
    Slot {
        name: "catalog",
        mode,
        permits,
    }
}

#[test]
fn dependency_order_and_contribution_order_are_distinct() {
    let a = book("a", "lib.author", &["lib.index"]);
    let z = book("z", "lib.index", &[]);
    let grants = [allow(&z), allow(&a)];
    for group in [[pick(&a), pick(&z)], [pick(&z), pick(&a)]] {
        let preview = resolve(&group, &[slot(Mode::Aggregate, &grants)]).unwrap();
        assert_eq!(
            preview
                .packages
                .iter()
                .map(|p| p.artifact.pin().id.as_str())
                .collect::<Vec<_>>(),
            ["z", "a"]
        );
        assert_eq!(
            preview
                .bindings
                .iter()
                .map(|b| b.permit.capability)
                .collect::<Vec<_>>(),
            ["lib.author", "lib.index"]
        );
    }
}

fn denied(picks: &[Pick<'_>], slots: &[Slot<'_>]) -> Fault {
    resolve(picks, slots).err().expect("应拒绝整组")
}

#[test]
fn missing_and_cycle_point_to_actual_packages() {
    let a = book("a", "query.a", &["index.b"]);
    let b = book("b", "index.b", &["notes.c"]);
    let c = book("c", "notes.c", &["index.b"]);
    assert_eq!(
        denied(&[pick(&b), pick(&a)], &[]),
        Fault::Missing(Site(0, 0))
    );
    assert_eq!(
        denied(&[pick(&c), pick(&a), pick(&b)], &[]),
        Fault::Cycle(vec![2, 0, 2])
    );
}

#[test]
fn collisions_do_not_elect_a_winner() {
    let a = book("a", "lib.query", &[]);
    let b = book("b", "lib.query", &[]);
    let c = book("c", "lib.search", &[]);
    assert_eq!(
        denied(&[pick(&a), pick(&a)], &[]),
        Fault::DuplicatePackage(0, 1)
    );
    assert_eq!(
        denied(&[pick(&a), pick(&b)], &[]),
        Fault::Name(Site(0, 0), Site(1, 0))
    );
    assert_eq!(
        denied(
            &[pick(&a), pick(&c)],
            &[slot(Mode::Exclusive, &[allow(&a), allow(&c)])]
        ),
        Fault::Exclusive(Site(0, 0), Site(1, 0))
    );
    for provider in [&a, &c] {
        let allowed = [allow(provider)];
        let selected = resolve(&[pick(provider)], &[slot(Mode::Exclusive, &allowed)]).unwrap();
        assert_eq!(selected.bindings.len(), 1);
        assert_eq!(selected.bindings[0].mode, Mode::Exclusive);
        assert_eq!(selected.bindings[0].permit.pin.id, provider.pin().id);
    }
}

#[test]
fn neither_package_nor_configuration_can_promote_itself() {
    let a = book("a", "lib.query", &[]);
    let old = book("a", "lib.other", &[]);
    let grant = allow(&a);
    let group = [pick(&a)];
    let site = Site(0, 0);
    for (wrong, expected) in [
        (
            Permit {
                layer: Layer::Product,
                ..grant
            },
            Fault::Denied(site),
        ),
        (
            Permit {
                origin: Origin::Builtin,
                ..grant
            },
            Fault::Denied(site),
        ),
        (
            Permit {
                pin: old.pin(),
                ..grant
            },
            Fault::Revision(site),
        ),
        (Permit { abi: 2, ..grant }, Fault::Version(site)),
        (
            Permit {
                capability: "lib.other",
                ..grant
            },
            Fault::Denied(site),
        ),
    ] {
        assert_eq!(denied(&group, &[slot(Mode::Exclusive, &[wrong])]), expected);
    }
    assert_eq!(denied(&group, &[]), Fault::Denied(site));
    assert_eq!(
        denied(&group, &[slot(Mode::Aggregate, &[grant, grant])]),
        Fault::Ambiguous(site)
    );
    assert_eq!(
        denied(&[], &[slot(Mode::Aggregate, &[grant])]),
        Fault::Unselected { slot: 0, permit: 0 }
    );
    assert!(resolve(&group, &[slot(Mode::Exclusive, &[grant])]).is_ok());
}

#[test]
fn explicit_rank_before_stable_capability_tie_break() {
    let a = book("a", "lib.a", &[]);
    let b = book("b", "lib.b", &[]);
    let c = book("c", "lib.c", &[]);
    let grants = [
        Permit {
            rank: Some(1),
            ..allow(&c)
        },
        Permit {
            rank: Some(1),
            ..allow(&b)
        },
        Permit {
            rank: Some(2),
            ..allow(&a)
        },
    ];
    for group in [
        [pick(&c), pick(&a), pick(&b)],
        [pick(&a), pick(&b), pick(&c)],
    ] {
        let bindings = resolve(&group, &[slot(Mode::Ordered, &grants)])
            .unwrap()
            .bindings;
        assert_eq!(
            bindings
                .iter()
                .map(|b| b.permit.capability)
                .collect::<Vec<_>>(),
            ["lib.b", "lib.c", "lib.a"]
        );
    }
}

#[test]
fn closed_shapes_and_capacity() {
    let a = book("a", "lib.query", &[]);
    let grant = allow(&a);
    assert_eq!(denied(&[pick(&a); 65], &[]), Fault::Limit);
    assert_eq!(
        denied(&[], &[slot(Mode::Ordered, &[grant])]),
        Fault::Slot(0)
    );
    assert_eq!(
        denied(&[], &[slot(Mode::Aggregate, &[]), slot(Mode::Ordered, &[])]),
        Fault::Slot(1)
    );
    assert!(resolve(&[], &[]).unwrap().bindings.is_empty());
}
