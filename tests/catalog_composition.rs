//! Extra consumer checks from the R2 review, independent of catalog internals.
use loushang::ai::{Catalog, CatalogError, CatalogLayers, ModelSource};

const LAB: &str = include_str!("../data/lab.json");

#[test]
fn ambiguity_keeps_all_three_endpoints_in_order() {
    let catalog = Catalog::from_json(LAB)
        .unwrap()
        .with_json(&LAB.replace("west", "south"))
        .unwrap()
        .with_json(&LAB.replace("west", "east"))
        .unwrap();
    let Err(CatalogError::Ambiguous(ids)) = catalog.resolve("lab/writer") else {
        panic!("all choices must be returned");
    };
    assert_eq!(
        ids.iter().map(|id| id.endpoint()).collect::<Vec<_>>(),
        ["east", "south", "west"]
    );
}

#[test]
fn appending_never_extends_non_explicit_endpoints_in_any_layer_mix() {
    let inputs: Vec<_> = ["a", "b", "c"]
        .map(|name| LAB.replace("writer", name))
        .into();
    for mask in 0..8 {
        let project = inputs
            .iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << i) != 0)
            .map(|(_, v)| v.as_str())
            .collect::<Vec<_>>();
        let user = inputs.iter().map(String::as_str).collect::<Vec<_>>();
        let current = CatalogLayers {
            user: &user,
            project: &project,
        }
        .build()
        .unwrap();
        for id in ["0", "aa", "z"] {
            assert_eq!(
                current.with_json(&LAB.replace("writer", id)).unwrap_err(),
                CatalogError::EndpointConflict
            );
        }
        let new = current
            .with_json(&LAB.replace("west", "east"))
            .unwrap()
            .with_json(&LAB.replace("west", "east").replace("writer", "second"))
            .unwrap();
        for (i, id) in ["a", "b", "c"].iter().enumerate() {
            let expected = if mask & (1 << i) != 0 {
                ModelSource::Project
            } else {
                ModelSource::User
            };
            let model = new.resolve(&format!("lab:west:{id}")).unwrap();
            assert_eq!(model.source(), expected);
            assert_eq!(current.get(model.id()).unwrap(), model);
        }
    }
}
