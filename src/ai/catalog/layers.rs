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

/// 只在本次构建中有效。用户及项目下标各自从零开始。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Declaration {
    Builtin,
    User(usize),
    Project(usize),
}

impl Declaration {
    fn source(self) -> ModelSource {
        match self {
            Self::Builtin => ModelSource::Builtin,
            Self::User(_) => ModelSource::User,
            Self::Project(_) => ModelSource::Project,
        }
    }
}

impl std::fmt::Display for Declaration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Builtin => write!(f, "内置目录"),
            Self::User(i) => write!(f, "用户层[{i}]"),
            Self::Project(i) => write!(f, "项目层[{i}]"),
        }
    }
}

/// 原始 SDK 错误可供程序匹配。对外只显示位置，避免在冲突时输出输入的 ID。
pub struct LayerError {
    pub at: Declaration,
    /// 可含用户提供的模型身份，不应直接用于日志。
    pub error: CatalogError,
}

impl std::fmt::Display for LayerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}构建失败", self.at)
    }
}
impl std::fmt::Debug for LayerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}
impl std::error::Error for LayerError {}

/// 生效目录和与之同时构建的来源记录。
pub struct LayeredCatalog {
    catalog: Catalog,
    origins: BTreeMap<ModelId, Vec<Declaration>>,
}

impl LayeredCatalog {
    /// 查询当前胜出的完整绑定。
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }
    /// 首项是胜者，其余是按优先级排列的较低层。不存在时为空。
    pub fn origins(&self, id: &ModelId) -> &[Declaration] {
        self.origins.get(id).map(Vec::as_slice).unwrap_or_default()
    }
}

impl CatalogLayers<'_> {
    /// 每个声明均会校验，项目层和用户层按完整身份依次优先于内置层。
    pub fn build(&self) -> Result<Catalog, CatalogError> {
        self.compose(|_, _| {}).map_err(|e| e.error)
    }

    /// 在同一次构建中保留声明次序。撤层时须重新构建，不能据此直接改道。
    pub fn build_with_origins(&self) -> Result<LayeredCatalog, LayerError> {
        let mut origins: BTreeMap<_, Vec<_>> = BTreeMap::new();
        let catalog =
            self.compose(|id, at| origins.entry(id.clone()).or_default().insert(0, at))?;
        Ok(LayeredCatalog { catalog, origins })
    }

    fn documents(&self) -> impl Iterator<Item = (Declaration, &str)> {
        let user = self
            .user
            .iter()
            .enumerate()
            .map(|(i, &text)| (Declaration::User(i), text));
        let project = self
            .project
            .iter()
            .enumerate()
            .map(|(i, &text)| (Declaration::Project(i), text));
        user.chain(project)
    }

    fn compose(
        &self,
        mut record: impl FnMut(&ModelId, Declaration),
    ) -> Result<Catalog, LayerError> {
        let builtin = Catalog::builtin().map_err(|error| LayerError {
            at: Declaration::Builtin,
            error,
        })?;
        for m in builtin.models() {
            record(m.id(), Declaration::Builtin);
        }
        if self.user.is_empty() && self.project.is_empty() {
            return Ok(builtin);
        }
        let mut choices: BTreeMap<ModelId, Model> = builtin
            .models()
            .map(|m| (m.id.clone(), m.clone()))
            .collect();
        let mut user_endpoints = BTreeMap::new();
        let mut project_endpoints = BTreeMap::new();
        for (at, document) in self.documents() {
            let endpoints = if matches!(at, Declaration::Project(_)) {
                &mut project_endpoints
            } else {
                &mut user_endpoints
            };
            apply(&mut choices, endpoints, at, document, &mut record)
                .map_err(|error| LayerError { at, error })?;
        }
        Ok(Catalog(choices.into_values().collect()))
    }
}

// 一层内的端点约束跨文档延续，不约束其他层中同端点的兄弟模型。
fn apply(
    choices: &mut BTreeMap<ModelId, Model>,
    endpoints: &mut BTreeMap<(String, String), super::EndpointFacts>,
    at: Declaration,
    document: &str,
    record: &mut impl FnMut(&ModelId, Declaration),
) -> Result<(), CatalogError> {
    let source = at.source();
    for mut model in Catalog::validate_batch(load::external(document)?)? {
        let id = &model.id;
        if choices.get(id).is_some_and(|old| old.source == source) {
            return Err(CatalogError::Duplicate(id.clone()));
        }
        let key = (id.provider.clone(), id.endpoint.clone());
        let prior = endpoints
            .entry(key)
            .or_insert_with(|| model.endpoint.clone());
        if *prior != model.endpoint {
            return Err(CatalogError::EndpointConflict);
        }
        model.source = source;
        record(id, at);
        choices.insert(id.clone(), model);
    }
    Ok(())
}
