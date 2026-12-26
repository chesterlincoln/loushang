use loushang::harness::plugins::{
    manifest::Error as Manifest,
    resources::{Package, skills::*},
};
use std::fs;

fn single(id: &str, name: &str, dependency: &str) -> Package {
    let data = format!(
        r#"{{"resource_version":1,"id":"{id}","dependencies":["{dependency}"],"resources":[{{"name":"{name}","description":"d","kind":"skill","text":"t"}}]}}"#
    );
    Package::builtin(id, data.as_bytes()).unwrap()
}
#[test]
fn package_cycle_is_reported_before_collision_with_private_route() {
    let t = tempfile::tempdir().unwrap();
    fs::write(
        t.path().join("SKILL.md"),
        include_bytes!("../data/skills/SKILL.md"),
    )
    .unwrap();
    let roots = [Root {
        path: t.path(),
        rank: Rank::User,
        required: true,
    }];
    let l = Library::new().unwrap();
    let plan = l
        .discover(&roots, vec![], Policy::default(), || Ok(()))
        .unwrap();
    let id = &plan.report().sources[0].revision.id;
    for input in [&[][..], &roots[..]] {
        let packages = vec![single("a", id, "b"), single("b", "other", "a")];
        let got = l
            .discover(input, packages, Policy::default(), || Ok(()))
            .err();
        assert!(l.report().is_none());
        assert_eq!(got, Some(Error::Manifest(Manifest::Cycle(vec![0, 1, 0]))));
    }
}
