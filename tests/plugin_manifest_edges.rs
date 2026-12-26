use loushang::harness::plugins::{
    Registry,
    manifest::{Candidate, Directory, Error},
};
use serde_json::json;
use std::{fs, io::ErrorKind};

fn declaration(id: &str, deps: &[&str], tools: &[&str]) -> String {
    let capabilities: Vec<_> = tools
        .iter()
        .map(|name| json!({"name": name, "operation":"read", "description":"查阅"}))
        .collect();
    json!({"id":id,"version":1,"dependencies":deps,"capabilities":capabilities}).to_string()
}

fn package(id: &str, deps: &[&str], tools: &[&str]) -> Candidate {
    Candidate::builtin(id, declaration(id, deps, tools).as_bytes()).unwrap()
}

#[test]
fn names_and_same_source_revisions_are_checked_separately() {
    let dir = tempfile::tempdir().unwrap();
    let valid = format!("{}.json", "n".repeat(64));
    let path = dir.path().join(&valid);
    fs::write(&path, declaration("a", &[], &["one"])).unwrap();
    let opened = Directory::open(dir.path()).unwrap();
    let first = opened.inspect(&valid).unwrap();
    fs::write(&path, declaration("b", &[], &["two"])).unwrap();
    let second = Directory::open(dir.path())
        .unwrap()
        .inspect(&valid)
        .unwrap();
    assert_eq!(first.source(), second.source());
    assert_ne!(first.revision(), second.revision());
    let registry = Registry::new(&["read"]).unwrap();
    assert_eq!(
        registry.preview(&[first, second]).err(),
        Some(Error::DuplicateSource(0, 1))
    );
    fs::remove_file(path).unwrap();
    assert_eq!(
        opened.inspect(&valid).err(),
        Some(Error::Io(ErrorKind::NotFound))
    );
    for invalid in [format!("n{valid}"), ".json".into()] {
        let bad = dir.path().join(invalid);
        fs::write(&bad, b"").unwrap();
        assert_eq!(Directory::open(dir.path()).err(), Some(Error::Path));
        fs::remove_file(bad).unwrap();
    }
}

#[test]
fn legacy_and_checked_fields_share_byte_limits() {
    let text = declaration(&"A".repeat(64), &[], &["lookup"]);
    let exact = text.replace("查阅", &format!("{}ab", "阅".repeat(170)));
    let mut registry = Registry::new(&["read"]).unwrap();
    let rev = registry.install(&exact).unwrap();
    let checked = Candidate::builtin("local", exact.as_bytes()).unwrap();
    assert_eq!(checked.revision(), &rev);
    assert_eq!(checked.contributions()[0].description.len(), 512);
    for bad in [
        text.replace("查阅", &"阅".repeat(171)),
        text.replace(&"A".repeat(64), &"A".repeat(65)),
        declaration("a", &[], &["dup", "dup"]),
        text.replace("查阅", "x\u{2069}"),
    ] {
        let mut fresh = Registry::new(&["read"]).unwrap();
        assert_eq!(
            fresh.install(&bad),
            Err(loushang::harness::plugins::Error::Invalid)
        );
        assert_eq!(
            Candidate::builtin("local", bad.as_bytes()).err(),
            Some(Error::Schema)
        );
    }
}

#[test]
fn diagnostic_positions_refer_to_input_not_sorted_packages() {
    let registry = Registry::new(&["read"]).unwrap();
    let first = || package("z", &[], &["first", "common"]);
    let clash = package("a", &[], &["second", "third", "common"]);
    assert_eq!(
        registry.preview(&[first(), clash]).err(),
        Some(Error::NameConflict((0, 1), (1, 2)))
    );
    let missing = package("a", &["z", "other"], &["extra"]);
    assert_eq!(
        registry.preview(&[first(), missing]).err(),
        Some(Error::Missing(1, 1))
    );
    let reserved = package("a", &[], &["second", "read"]);
    assert_eq!(
        registry.preview(&[first(), reserved]).err(),
        Some(Error::ReservedName(1, 1))
    );
    let mut text = declaration("a", &[], &["second", "extra"]);
    let start = text.rfind("read").unwrap();
    text.replace_range(start..start + 4, "write");
    let unknown = Candidate::builtin("a", text.as_bytes()).unwrap();
    assert_eq!(
        registry.preview(&[first(), unknown]).err(),
        Some(Error::UnknownOperation(1, 1))
    );
}

#[test]
fn every_four_package_graph_matches_exhaustive_permutation_search() {
    // 4 个包，每对不同的包都可独立选择一条依赖边。用全排列直接查找最小合法序列。
    let ids = ["d", "b", "a", "c"];
    let registry = Registry::new(&["read"]).unwrap();
    let mut permutations = Vec::new();
    for a in 0..4 {
        for b in 0..4 {
            for c in 0..4 {
                for d in 0..4 {
                    let order = [a, b, c, d];
                    if (0..4).all(|i| order.contains(&i)) {
                        permutations.push(order);
                    }
                }
            }
        }
    }
    permutations.sort_by_key(|order| order.map(|i| ids[i]));
    for mask in 0..4096 {
        let mut edges = [[false; 4]; 4];
        let mut bit = 1;
        let mut chosen = Vec::new();
        for (i, &id) in ids.iter().enumerate() {
            let mut deps = Vec::new();
            for (j, &other) in ids.iter().enumerate() {
                if i != j {
                    if mask & bit != 0 {
                        edges[i][j] = true;
                        deps.push(other);
                    }
                    bit *= 2;
                }
            }
            chosen.push(package(id, &deps, &[id]));
        }
        let expected = permutations.iter().find(|order| {
            order
                .iter()
                .enumerate()
                .all(|(pos, &i)| order[pos + 1..].iter().all(|&j| !edges[i][j]))
        });
        let actual = registry.preview(&chosen);
        if let Some(order) = expected {
            let result = actual
                .unwrap()
                .iter()
                .map(|item| item.revision().id.as_str())
                .collect::<Vec<_>>();
            assert_eq!(result, order.map(|i| ids[i]), "mask {mask}");
        } else {
            let Some(Error::Cycle(path)) = actual.err() else {
                panic!("missing cycle for mask {mask}")
            };
            assert!((3..=5).contains(&path.len()));
            assert_eq!(path.first(), path.last());
            assert!(path.windows(2).all(|pair| edges[pair[0]][pair[1]]));
            for (i, node) in path[..path.len() - 1].iter().enumerate() {
                assert!(!path[..i].contains(node));
            }
        }
    }
}
