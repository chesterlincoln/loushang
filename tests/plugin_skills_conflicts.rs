use loushang::harness::plugins::{
    manifest::Error as Manifest,
    resources::{
        Package,
        skills::{Error, Library, Policy, Rank, Root},
    },
};
use std::fs;

fn packages() -> Vec<Package> {
    let base = include_bytes!("../data/resources/base.json");
    let peer = include_str!("../data/resources/peer.json").replace("dates", "outline");
    vec![
        Package::builtin("room", base).unwrap(),
        Package::builtin("dup", peer.as_bytes()).unwrap(),
    ]
}
fn expect_positions(roots: &[Root<'_>], policy: Policy) {
    let library = Library::new().unwrap();
    let actual = library.discover(roots, packages(), policy, || Ok(())).err();
    assert_eq!(
        actual,
        Some(Error::Manifest(Manifest::NameConflict((0, 0), (1, 0))))
    );
}
#[test]
fn package_only_cross_kind_conflict() {
    expect_positions(&[], Policy::default());
}
#[test]
fn package_cross_kind_conflict_with_incomplete_optional_root() {
    let t = tempfile::tempdir().unwrap();
    for name in ["a", "b"] {
        fs::write(t.path().join(name), b"").unwrap();
    }
    expect_positions(
        &[Root {
            path: t.path(),
            rank: Rank::User,
            required: false,
        }],
        Policy {
            entries: 1,
            ..Policy::default()
        },
    );
}
