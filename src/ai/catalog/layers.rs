//! Explicit, offline composition of independently validated model declarations.
use super::{Catalog, CatalogError, Model, ModelId, load};
use std::collections::BTreeMap;

/// Provenance of the winning declaration. Never proof of permission to use it.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelSource {
    Builtin,
    /// Supplied through Catalog::from_json or Catalog::with_json.
    Explicit,
    User,
    Project,
}

/// Ordered JSON documents supplied by the host, with no implicit filesystem access.
/// The host owns discovery, deduplication, input limits and trust decisions.
#[derive(Default)]
pub struct CatalogLayers<'a> {
    pub user: &'a [&'a str],
    pub project: &'a [&'a str],
}

impl CatalogLayers<'_> {
    /// Build a new snapshot. A project binding replaces the entire user or builtin
    /// binding with the same ID. Even shadowed declarations must be valid.
    pub fn build(&self) -> Result<Catalog, CatalogError> {
        let builtin = Catalog::builtin()?;
        if self.user.is_empty() && self.project.is_empty() {
            return Ok(builtin);
        }
        let mut choices: BTreeMap<_, _> = builtin
            .models()
            .map(|model| (model.id.clone(), model.clone()))
            .collect();
        apply(&mut choices, ModelSource::User, self.user)?;
        apply(&mut choices, ModelSource::Project, self.project)?;
        Ok(Catalog(choices.into_values().collect()))
    }
}

// Track endpoints only within this source. Lower-priority siblings may legitimately
// keep a different base URL or protocol after an individual model is replaced.
fn apply(
    choices: &mut BTreeMap<ModelId, Model>,
    source: ModelSource,
    documents: &[&str],
) -> Result<(), CatalogError> {
    let mut endpoints = BTreeMap::new();
    for document in documents {
        for mut model in Catalog::validate_batch(load::external(document)?)? {
            let id = &model.id;
            if choices.get(id).is_some_and(|old| old.source == source) {
                return Err(CatalogError::Duplicate(id.clone()));
            }
            let key = (id.provider.clone(), id.endpoint.clone());
            let (protocol, url) = endpoints
                .entry(key)
                .or_insert_with(|| (model.protocol, model.base_url.clone()));
            if *protocol != model.protocol || *url != model.base_url {
                return Err(CatalogError::EndpointConflict);
            }
            model.source = source;
            choices.insert(id.clone(), model);
        }
    }
    Ok(())
}
