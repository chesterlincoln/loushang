use r18::*;

const EAST: Scope = Scope {
    product: "coding",
    project: "east",
    source: "s1",
};
const WEST: Scope = Scope {
    project: "west",
    source: "s2",
    ..EAST
};
const GRANT: Grant = Grant {
    scope: EAST,
    viewer: "user",
    generation: 3,
    target: "job",
};
const ITEM: Record<'static> = Record {
    product: EAST.product,
    project: EAST.project,
    id: "a",
    title: Some("月报"),
    version: 1,
    visibility: Visibility::Inputs,
    entries: &[Entry::Begin("一"), Entry::Other, Entry::Committed("二")],
};

fn host<'a>(items: &'a [Result<Record<'a>, Error>]) -> Host<'a> {
    Host {
        observed_for: GRANT,
        current: Some(GRANT),
        items: Ok(items),
    }
}

#[test]
fn damaged_neighbor_disables_selection_until_rescan() {
    let partial = host(&[Ok(ITEM), Err(Error::Corrupt)]);
    let list = partial.list(EAST).unwrap();
    assert_eq!(list.gaps(), &[Error::Corrupt]);
    let row = &list.rows()[0];
    assert_eq!(row.state(), State::Unverified);
    let repaired = host(&[Ok(ITEM)]);
    assert!(matches!(
        row.preview(&repaired, "a"),
        Err(Error::Incomplete)
    ));
    let fresh = repaired.list(EAST).unwrap();
    assert!(fresh.gaps().is_empty());
    assert_eq!(fresh.rows()[0].state(), State::Readable);
}

#[test]
fn equal_titles_and_ids_stay_in_the_requested_project() {
    let east = host(&[Ok(ITEM)]);
    let west = Host {
        current: Some(Grant {
            scope: WEST,
            ..GRANT
        }),
        observed_for: Grant {
            scope: WEST,
            ..GRANT
        },
        items: Ok(&[Ok(Record {
            project: WEST.project,
            entries: &[Entry::Begin("西")],
            ..ITEM
        })]),
    };
    let other = west.list(WEST).unwrap();
    let here = east.list(EAST).unwrap();
    let a = &here.rows()[0];
    let b = &other.rows()[0];
    assert_eq!(a.title(), Some("月报"));
    assert_eq!(a.title(), b.title());
    assert_eq!(a.id(), b.id());
    assert_eq!(b.scope().project, "west");
    assert!(matches!(a.preview(&west, "a"), Err(Error::Denied)));
    assert_eq!(b.preview(&west, "a").unwrap().next(), Some((1, "西")));
    let replaced_root = Host {
        observed_for: Grant {
            scope: Scope {
                source: "s2",
                ..EAST
            },
            ..GRANT
        },
        items: Err(Error::Busy),
        ..east
    };
    assert!(matches!(replaced_root.list(EAST), Err(Error::Denied)));
}

#[test]
fn duplicate_and_partial_are_distinct_from_empty_or_inaccessible() {
    assert!(host(&[]).list(EAST).unwrap().rows().is_empty());
    let locked = Host {
        items: Err(Error::Busy),
        ..host(&[])
    };
    assert!(matches!(locked.list(EAST), Err(Error::Busy)));
    assert!(matches!(locked.list(WEST), Err(Error::Denied)));
    let duplicates = host(&[Ok(ITEM), Ok(ITEM)]);
    let list = duplicates.list(EAST).unwrap();
    assert!(list.gaps().is_empty());
    assert_eq!(list.rows().len(), 1);
    assert_eq!(list.rows()[0].state(), State::Duplicate);
    assert_eq!(list.rows()[0].title(), None);
    assert!(matches!(
        list.rows()[0].preview(&duplicates, "a"),
        Err(Error::Conflict)
    ));
    let masked = host(&[
        Ok(ITEM),
        Ok(Record {
            visibility: Visibility::Hidden,
            ..ITEM
        }),
    ]);
    assert_eq!(
        masked.list(EAST).unwrap().rows()[0].state(),
        State::Duplicate
    );
    let mut items = [Ok(ITEM); 257];
    items[1..].fill(Ok(Record {
        project: "elsewhere",
        ..ITEM
    }));
    assert!(host(&items[..256]).list(EAST).unwrap().gaps().is_empty());
    let truncated = host(&items).list(EAST).unwrap();
    assert_eq!(truncated.gaps(), &[Error::Limit]);
    assert_eq!(truncated.rows()[0].state(), State::Unverified);
}

#[test]
fn metadata_and_each_text_need_their_own_visibility() {
    let h = host(&[
        Ok(Record {
            id: "c",
            visibility: Visibility::Title,
            ..ITEM
        }),
        Ok(Record {
            id: "b",
            visibility: Visibility::Hidden,
            ..ITEM
        }),
        Ok(Record {
            id: "d",
            product: "other",
            ..ITEM
        }),
        Ok(Record {
            project: "west",
            ..ITEM
        }),
        Ok(Record {
            entries: &[
                Entry::Begin("一"),
                Entry::Hidden,
                Entry::Other,
                Entry::Committed("一"),
            ],
            ..ITEM
        }),
    ]);
    let list = h.list(EAST).unwrap();
    let rows = list.rows();
    assert_eq!(rows.iter().map(Row::id).collect::<Vec<_>>(), ["a", "c"]);
    assert!(matches!(rows[1].preview(&h, "c"), Err(Error::Denied)));
    let mut read = rows[0].preview(&h, "a").unwrap().rev();
    assert_eq!(read.next(), Some((4, "一")));
    assert_eq!(read.next(), Some((1, "一")));
    assert_eq!(read.next(), None);
    assert_eq!(
        rows[0].preview(&h, "a").unwrap().next_back(),
        Some((4, "一"))
    );
    let missing = host(&[Ok(Record {
        entries: &[Entry::Begin("一"), Entry::Unverified],
        ..ITEM
    })]);
    assert!(matches!(
        missing.list(EAST).unwrap().rows()[0].preview(&missing, "a"),
        Err(Error::Incomplete)
    ));
}

#[test]
fn recheck_access_and_version_on_every_preview() {
    let mut h = host(&[Ok(ITEM)]);
    let list = h.list(EAST).unwrap();
    let row = &list.rows()[0];
    assert!(matches!(row.preview(&h, "b"), Err(Error::Stale)));
    for current in [
        None,
        Some(Grant {
            target: "other",
            ..GRANT
        }),
        Some(Grant {
            viewer: "another",
            ..GRANT
        }),
        Some(Grant {
            generation: 4,
            ..GRANT
        }),
    ] {
        h.current = current;
        if let Some(grant) = current {
            h.observed_for = grant;
        }
        assert!(matches!(row.preview(&h, "a"), Err(Error::Denied)));
    }
    // The same identity may move in a fresh listing. The old index cannot select a neighbor.
    let moved = host(&[
        Ok(Record {
            id: "b",
            entries: &[Entry::Begin("邻居")],
            ..ITEM
        }),
        Ok(ITEM),
    ]);
    assert_eq!(row.preview(&moved, "a").unwrap().next(), Some((1, "一")));
    let changed = host(&[Ok(Record { version: 2, ..ITEM })]);
    assert!(matches!(row.preview(&changed, "a"), Err(Error::Stale)));
    let less = host(&[Ok(Record {
        visibility: Visibility::Title,
        ..ITEM
    })]);
    assert!(matches!(row.preview(&less, "a"), Err(Error::Denied)));
    assert!(matches!(
        row.preview(&host(&[Ok(ITEM), Err(Error::Busy)]), "a"),
        Err(Error::Incomplete)
    ));
    assert!(matches!(
        row.preview(&host(&[Ok(ITEM), Ok(ITEM)]), "a"),
        Err(Error::Conflict)
    ));
    assert_eq!(
        row.preview(&host(&[Ok(ITEM)]), "a")
            .unwrap()
            .collect::<Vec<_>>(),
        [(1, "一"), (3, "二")]
    );
}

#[test]
fn switching_target_cannot_relabel_a_previous_scan() {
    let h = Host {
        current: Some(Grant {
            target: "other",
            ..GRANT
        }),
        ..host(&[Ok(ITEM)])
    };
    assert!(matches!(h.list(EAST), Err(Error::Denied)));
}
