use loushang::ai::{Catalog, CatalogError, ModelId};
use std::collections::BTreeMap;

#[test]
fn every_full_and_short_choice_matches_the_frozen_list() {
    let catalog = Catalog::builtin().unwrap();
    let rows = include_str!("../scripts/readiness/tests/matrix.txt").lines();
    assert_eq!(rows.clone().count(), 44);
    assert_eq!(catalog.models().len(), 44);
    let mut groups = BTreeMap::new();
    for (line, model) in rows.zip(catalog.models()) {
        let mut fields = line.split_whitespace();
        let full = fields.next().unwrap();
        let protocol = fields.next().unwrap();
        let [provider, _, name]: [&str; 3] =
            full.split(':').collect::<Vec<_>>().try_into().unwrap();
        assert_eq!(model.id().to_string(), full);
        let resolved = catalog.resolve(full).unwrap();
        assert_eq!(resolved.id().to_string(), full);
        assert_eq!(resolved.protocol().to_string(), protocol);
        groups
            .entry((provider, name))
            .or_insert_with(Vec::new)
            .push(full);
    }

    for ((provider, name), ids) in groups {
        for sep in [':', '/'] {
            let choice = format!("{provider}{sep}{name}");
            match catalog.resolve(&choice) {
                Ok(model) => assert_eq!(ids, [model.id().to_string()], "{choice}"),
                Err(CatalogError::Ambiguous(options)) => {
                    assert!(ids.len() > 1, "{choice}");
                    assert_eq!(
                        ids,
                        options.iter().map(ModelId::to_string).collect::<Vec<_>>(),
                        "{choice}"
                    );
                }
                Err(error) => panic!("{choice} {error}"),
            }
        }
    }
}
