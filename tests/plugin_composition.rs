use loushang::harness::plugins::composition::Error as Fault;
use loushang::harness::plugins::{author::*, composition::*};

fn book(id: &str, cap: &str, deps: &[&str]) -> Artifact {
    pack(declaration(id, cap, deps), &[]).unwrap()
}

fn declaration(id: &str, cap: &str, deps: &[&str]) -> Manifest {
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
    }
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

#[test]
fn release_alone_and_wrong_package_are_rejected() {
    let a = book("a", "lib.a", &[]);
    let mut expected = Pin {
        id: "a".into(),
        release: 1,
        sha256: a.pin().sha256.clone(),
    };
    let check = |pin: &Pin| {
        let permit = Permit { pin, ..allow(&a) };
        denied(&[pick(&a)], &[slot(Mode::Exclusive, &[permit])])
    };
    assert_eq!(check(&expected), Fault::Revision(Site(0, 0)));
    expected.release = 2;
    expected.id = "another".into();
    assert_eq!(check(&expected), Fault::Denied(Site(0, 0)));
}

#[test]
fn partial_choice_preserves_previous_view_until_complete_retry_and_release() {
    use std::rc::Rc;
    let mut m = declaration("books", "lib.list", &[]);
    m.capabilities.push(Capability {
        id: "lib.search".into(),
        abi: 1,
        implementation: "query".into(),
    });
    let book = Rc::new(pack(m, &[]).unwrap());
    let weak = Rc::downgrade(&book);
    let permits = [allow(&book)];
    let search = [Permit {
        capability: "lib.search",
        rank: Some(u16::MAX),
        ..permits[0]
    }];
    let both = [
        slot(Mode::Exclusive, &permits),
        Slot {
            name: "Search",
            mode: Mode::Ordered,
            permits: &search,
        },
    ];
    let previous = resolve(&[pick(&book)], &both).unwrap();
    assert_eq!(
        denied(&[pick(&book)], &both[..1]),
        Fault::Denied(Site(0, 1))
    );
    assert_eq!(previous.bindings.len(), 2);
    assert_eq!(previous.bindings[0].slot, "Search");
    assert_eq!(previous.bindings[0].permit.rank, Some(u16::MAX));
    assert_eq!(previous.bindings[1].permit.capability, "lib.list");
    let retry = resolve(&[pick(&book)], &both).unwrap();
    assert_eq!(retry.bindings.len(), 2);
    assert!(std::ptr::eq(retry.packages[0].artifact, book.as_ref()));
    assert!(std::ptr::eq(retry.bindings[0].permit.pin, book.pin()));
    drop((previous, retry));
    drop(book);
    assert!(weak.upgrade().is_none());
}

#[test]
fn resource_only_bundle_has_no_contribution() {
    let mut m = declaration("guide", "lib.list", &[]);
    m.capabilities.clear();
    m.implementations.clear();
    m.permissions.clear();
    m.resources.push(Resource {
        name: "note".into(),
        kind: "prompt".into(),
        description: "提示".into(),
    });
    let guide = pack(m, &[("note", "限本地")]).unwrap();
    assert_eq!(denied(&[pick(&guide)], &[]), Fault::NoCapability(0));
}

#[test]
fn shared_providers_follow_requirement_order_once() {
    let a = book("a", "lib.a", &["lib.d", "lib.c"]);
    let b = book("b", "lib.b", &["lib.c"]);
    let c = book("c", "lib.c", &[]);
    let d = book("d", "lib.d", &[]);
    let permits = [allow(&a), allow(&b), allow(&c), allow(&d)];
    let out = resolve(
        &[pick(&b), pick(&c), pick(&d), pick(&a)],
        &[slot(Mode::Aggregate, &permits)],
    )
    .unwrap();
    assert_eq!(
        out.packages
            .iter()
            .map(|p| p.artifact.pin().id.as_str())
            .collect::<Vec<_>>(),
        ["d", "c", "a", "b"]
    );
}

fn full_bundle(i: usize) -> Artifact {
    let id = format!("P{i:063}");
    let mut m = declaration(&id, "lib.a", &[]);
    m.capabilities = (0..32)
        .map(|j| Capability {
            id: format!("{id}.c{j:063}"),
            abi: 1,
            implementation: "query".into(),
        })
        .collect();
    let mut bytes = pack(m, &[]).unwrap().bytes().to_vec();
    bytes.resize(65_536, b' ');
    verify(&bytes, None).unwrap()
}

#[test]
fn full_group_fits_and_one_extra_permit_or_slot_fails() {
    let books: Vec<_> = (0..64).map(full_bundle).collect();
    let picks: Vec<_> = books.iter().rev().map(pick).collect();
    let mut permits: Vec<_> = books
        .iter()
        .flat_map(|b| {
            b.manifest().capabilities.iter().map(|c| Permit {
                capability: &c.id,
                ..allow(b)
            })
        })
        .collect();
    assert_eq!(permits.len(), 2048);
    let slots: Vec<_> = books
        .iter()
        .zip(permits.as_chunks::<32>().0)
        .map(|(b, group)| Slot {
            name: &b.pin().id,
            mode: Mode::Aggregate,
            permits: group,
        })
        .collect();
    let out = resolve(&picks, &slots).unwrap();
    assert_eq!(out.packages.len(), 64);
    assert_eq!(out.bindings.len(), 2048);
    assert!(
        out.packages
            .iter()
            .zip(&books)
            .all(|(p, b)| std::ptr::eq(p.artifact, b))
    );
    let mut slots = slots;
    slots.push(slot(Mode::Aggregate, &[]));
    assert_eq!(denied(&picks, &slots), Fault::Limit);
    permits.push(permits[0]);
    let (first, rest) = permits.split_at(1);
    assert_eq!(
        denied(
            &picks,
            &[
                slot(Mode::Aggregate, first),
                Slot {
                    name: "other",
                    mode: Mode::Aggregate,
                    permits: rest
                }
            ]
        ),
        Fault::Limit
    );
}

#[test]
fn invalid_slot_declarations_fail_before_matching() {
    let a = book("a", "lib.query", &[]);
    let grant = allow(&a);
    for name in ["", "x-", "a.b", &"s".repeat(65)] {
        let invalid = Slot {
            name,
            ..slot(Mode::Aggregate, &[])
        };
        assert_eq!(denied(&[], &[invalid]), Fault::Slot(0));
    }
    let long = Pin {
        id: "z".repeat(65),
        release: 2,
        sha256: a.pin().sha256.clone(),
    };
    for invalid in [
        Permit {
            pin: &long,
            ..grant
        },
        Permit {
            capability: &"x".repeat(130),
            ..grant
        },
        Permit {
            rank: Some(0),
            ..grant
        },
    ] {
        assert_eq!(
            denied(&[], &[slot(Mode::Exclusive, &[invalid])]),
            Fault::Slot(0)
        );
    }
}
