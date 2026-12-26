use loushang::harness::context::*;
fn entry(id: &str, n: u64, group: Option<&str>, p: i32, pin: bool) -> Item<()> {
    Item {
        id: id.into(),
        estimated: n,
        content: (),
        group: group.map(String::from),
        priority: p,
        pinned: pin,
    }
}
fn ids(items: &[&Item<()>]) -> Vec<String> {
    items.iter().map(|x| x.id.clone()).collect()
}
fn check(
    items: &[Item<()>],
    target: u64,
    order: Order,
    choice: &[&str],
    missing: &[&str],
    cost: u64,
) {
    let b = Bundle::new(items).unwrap();
    let Outcome::Packed(result) = b.pack(target, order) else {
        panic!("unexpected overflow")
    };
    assert_eq!(ids(&result.selected), choice);
    assert_eq!(ids(&result.omitted), missing);
    assert_eq!(result.selected_tokens, cost);
    assert_eq!(result.omitted_tokens + cost, b.usage(None).unwrap().total);
}
#[test]
fn conservative_limits_and_rounding() {
    assert_eq!(
        Budget::new(101, 80, 20).unwrap(),
        Budget {
            percent_limit: 80,
            reserve_limit: 81,
            threshold: 80,
            constraint: Constraint::Percent
        }
    );
    assert_eq!(
        Budget::new(101, 80, 21).unwrap().constraint,
        Constraint::Both
    );
    assert_eq!(Budget::new(101, 80, 22).unwrap().threshold, 79);
    assert_eq!(
        Budget::new(u64::MAX, 100, 1).unwrap().constraint,
        Constraint::Reserve
    );
    assert_eq!(Budget::new(1, 1, 0).unwrap().threshold, 0);
    assert_eq!(Budget::new(1, 100, 1).unwrap().threshold, 0);
    for args in [(0, 90, 0), (9, 0, 0), (9, 101, 0), (9, 75, 10)] {
        assert_eq!(
            Budget::new(args.0, args.1, args.2),
            Err(Error::InvalidBudget)
        );
    }
}
#[test]
fn observed_prefix_and_tail_are_not_double_counted() {
    let items = [
        Item::new("one", 8, ()),
        Item::new("two", 13, ()),
        Item::new("three", 21, ()),
    ];
    let b = Bundle::new(&items).unwrap();
    assert_eq!(
        b.usage(None).unwrap(),
        Usage {
            observed: 0,
            trailing: 42,
            through: None,
            total: 42
        }
    );
    let cost = |through, tokens| b.usage(Some(Observation { through, tokens }));
    assert_eq!(
        cost("two", 20).unwrap(),
        Usage {
            observed: 20,
            trailing: 21,
            through: Some(1),
            total: 41
        }
    );
    assert_eq!(cost("three", u64::MAX).unwrap().total, u64::MAX);
    assert_eq!(cost("gone", 1), Err(Error::UnknownAnchor));
    assert_eq!(cost("one", u64::MAX), Err(Error::Arithmetic));
    assert_eq!(
        Bundle::new(&[Item::new("a", u64::MAX, ()), Item::new("b", 1, ())]).err(),
        Some(Error::Arithmetic)
    );
}
#[test]
fn a_pin_pulls_the_matching_tool_result_even_at_overflow() {
    let items = [
        entry("a", 2, None, 10, false),
        entry("b", 1, Some("x"), -1, true),
        entry("c", 6, Some("x"), 0, false),
        entry("d", 1, None, 1, false),
    ];
    for order in [Order::Insertion, Order::Recent, Order::Priority] {
        let Outcome::Overflow { required, pinned } = Bundle::new(&items).unwrap().pack(6, order)
        else {
            panic!("pinned group was lost")
        };
        assert_eq!(required, 7);
        assert_eq!(ids(&pinned), ["b", "c"]);
        check(&items, 8, order, &["b", "c", "d"], &["a"], 8);
    }
}
#[test]
fn rank_by_group_but_render_in_source_order() {
    let items = [
        entry("a", 2, None, -2, false),
        entry("b", 2, Some("x"), i32::MIN, false),
        entry("c", 1, Some("x"), -1, false),
        entry("d", 2, None, -2, false),
        entry("e", 4, None, -3, false),
    ];
    check(&items, 5, Order::Priority, &["a", "b", "c"], &["d", "e"], 5);
    check(
        &items,
        4,
        Order::Insertion,
        &["a", "d"],
        &["b", "c", "e"],
        4,
    );
    check(&items, 4, Order::Recent, &["e"], &["a", "b", "c", "d"], 4);
    check(&items, 3, Order::Recent, &["d"], &["a", "b", "c", "e"], 2);
    check(&items, 7, Order::Recent, &["d", "e"], &["a", "b", "c"], 6);
}
#[test]
fn empty_zero_and_exact_maximum_are_supported() {
    check(&[], 0, Order::Recent, &[], &[], 0);
    let entries = [Item::new("α", 0, ()), Item::new("β", u64::MAX, ())];
    check(&entries, 0, Order::Priority, &["α"], &["β"], 0);
    check(
        &entries,
        u64::MAX,
        Order::Priority,
        &["α", "β"],
        &[],
        u64::MAX,
    );
}
#[test]
fn ambiguous_metadata_is_rejected() {
    for name in ["", " ", "x\n", " x", "x ", "a\tb", &"甲".repeat(43)] {
        assert_eq!(
            Bundle::new(&[Item::new(name, 1, ())]).err(),
            Some(Error::InvalidId)
        );
        assert_eq!(
            Bundle::new(&[entry("x", 1, Some(name), 1, false)]).err(),
            Some(Error::InvalidId)
        );
    }
    assert_eq!(
        Bundle::new(&[Item::new("same", 1, ()), Item::new("same", 2, ())]).err(),
        Some(Error::Duplicate)
    );
    let rows = [
        entry("A", 0, Some("A"), 1, false),
        Item::new("B", 0, ()),
        entry("C", 0, Some("A"), 1, false),
    ];
    assert_eq!(Bundle::new(&rows).err(), Some(Error::SplitGroup));
    Bundle::new(&[Item::new("x".repeat(128), 1, ())]).unwrap();
}
#[test]
fn candidate_limit_is_inclusive() {
    let items: Vec<_> = (0..=65536)
        .map(|i| Item::new(i.to_string(), 1, ()))
        .collect();
    assert_eq!(Bundle::new(&items).err(), Some(Error::Limit));
    assert_eq!(
        Bundle::new(&items[..65536])
            .unwrap()
            .usage(None)
            .unwrap()
            .total,
        65536
    );
}
