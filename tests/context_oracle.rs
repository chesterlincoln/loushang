//! Choose the lexicographically best legal subset by enumeration. This
//! deliberately does not reproduce the production greedy algorithm.
use loushang::harness::context::{Bundle, Item, Order, Outcome};

fn bits(items: &[&Item<usize>]) -> usize {
    assert!(items.windows(2).all(|p| p[0].content < p[1].content));
    items.iter().fold(0, |mask, i| mask | 1 << i.content)
}

#[test]
fn every_partition_and_pin_set_of_four() {
    for cuts in 0..8 {
        let mut group = [0usize; 4];
        for i in 1..4 {
            group[i] = group[i - 1] + ((cuts >> (i - 1)) & 1);
        }
        let sets: Vec<usize> = (0..=group[3])
            .map(|n| (0..4).filter(|&i| group[i] == n).map(|i| 1 << i).sum())
            .collect();
        for pins in 0..16 {
            let fixed = sets
                .iter()
                .filter(|&&g| g & pins != 0)
                .fold(0, |m, g| m | g);
            for costs in [[1, 1, 1, 1], [0, 2, 1, 4], [5, 2, 1, 0], [0, 0, 0, 0]] {
                let price = |mask: usize| {
                    (0..4)
                        .filter(|i| mask & (1 << i) != 0)
                        .map(|i| costs[i])
                        .sum::<u64>()
                };
                for priorities in [[0; 4], [-3, -1, -2, -1], [i32::MAX, 0, i32::MIN, 3]] {
                    let items: Vec<_> = (0..4)
                        .map(|i| Item {
                            id: i.to_string(),
                            estimated: costs[i],
                            group: Some(group[i].to_string()),
                            priority: priorities[i],
                            pinned: pins & (1 << i) != 0,
                            content: i,
                        })
                        .collect();
                    let bundle = Bundle::new(&items).unwrap();
                    for order in [Order::Insertion, Order::Recent, Order::Priority] {
                        let mut rank = sets.clone();
                        match order {
                            Order::Insertion => (),
                            Order::Recent => rank.reverse(),
                            Order::Priority => rank.sort_by_key(|g| {
                                std::cmp::Reverse(
                                    (0..4)
                                        .filter(|i| g & (1 << i) != 0)
                                        .map(|i| priorities[i])
                                        .max(),
                                )
                            }),
                        }
                        for limit in 0..=8 {
                            let best = (0usize..16)
                                .filter(|&m| {
                                    m & pins == pins
                                        && price(m) <= limit
                                        && sets.iter().all(|g| m & g == 0 || m & g == *g)
                                })
                                .max_by_key(|&m| {
                                    rank.iter()
                                        .fold(0, |score, g| score * 2 + usize::from(m & g != 0))
                                });
                            match (best, bundle.pack(limit, order)) {
                                (None, Outcome::Overflow { required, pinned }) => {
                                    assert_eq!(bits(&pinned), fixed);
                                    assert_eq!(required, price(fixed));
                                }
                                (Some(mask), Outcome::Packed(s)) => {
                                    assert_eq!(bits(&s.selected), mask);
                                    assert_eq!(bits(&s.omitted), mask ^ 15);
                                    assert_eq!(s.selected_tokens, price(mask));
                                    assert_eq!(s.omitted_tokens, price(mask ^ 15));
                                }
                                _ => panic!(
                                    "wrong feasibility at cuts {cuts}, pins {pins}, target {limit}"
                                ),
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn skewed_groups_and_last_pin() {
    let mut items: Vec<_> = (0..65_536usize)
        .map(|i| Item::new(i.to_string(), 1, i))
        .collect();
    for i in &mut items[..32768] {
        i.group = Some("0".into());
    }
    items[32767].priority = i32::MAX;
    let Outcome::Packed(s) = Bundle::new(&items).unwrap().pack(32768, Order::Priority) else {
        panic!()
    };
    assert_eq!(s.selected.len(), 32768);
    assert_eq!(s.selected.last().unwrap().content, 32767);
    items[32767].pinned = true;
    items[65535].pinned = true;
    let b = Bundle::new(&items).unwrap();
    for order in [Order::Insertion, Order::Priority, Order::Recent] {
        let Outcome::Overflow { required, pinned } = b.pack(32768, order) else {
            panic!()
        };
        assert_eq!(required, 32769);
        assert_eq!(pinned.len(), 32769);
        let Outcome::Packed(s) = b.pack(32769, order) else {
            panic!()
        };
        assert_eq!(s.selected.len(), 32769);
        assert_eq!(s.selected.last().unwrap().content, 65535);
        assert_eq!(s.omitted.len(), 32767);
    }
}
