//! Immutable snapshots keep existing choices stable while new sources are loaded.
mod layers;
mod load;
pub use layers::{CatalogLayers, Declaration, LayerError, LayeredCatalog, ModelSource};

use serde::Deserialize;
use std::{fmt, str::FromStr, sync::OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum Protocol {
    #[serde(rename = "openai-completions")]
    OpenAiCompletions,
    #[serde(rename = "openai-responses")]
    OpenAiResponses,
    AnthropicMessages,
}

impl fmt::Display for Protocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::OpenAiCompletions => "openai-completions",
            Self::OpenAiResponses => "openai-responses",
            Self::AnthropicMessages => "anthropic-messages",
        })
    }
}

/// Stable, case-sensitive provider:endpoint:model identity. Never stores a shorthand.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModelId {
    provider: String,
    endpoint: String,
    model: String,
}

impl ModelId {
    fn endpoint_key(&self) -> (&str, &str) {
        (&self.provider, &self.endpoint)
    }

    pub fn provider(&self) -> &str {
        &self.provider
    }
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }
    pub fn model(&self) -> &str {
        &self.model
    }
}

impl fmt::Display for ModelId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.provider, self.endpoint, self.model)
    }
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

impl FromStr for ModelId {
    type Err = CatalogError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let mut parts = value.split(':');
        let mut next = || {
            parts
                .next()
                .filter(|s| valid_id(s))
                .map(String::from)
                .ok_or(CatalogError::InvalidSelector)
        };
        let id = Self {
            provider: next()?,
            endpoint: next()?,
            model: next()?,
        };
        if parts.next().is_some() {
            return Err(CatalogError::InvalidSelector);
        }
        Ok(id)
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Eq, Hash, PartialEq)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum Modality {
    Text,
    Image,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DeclaredCapabilities {
    context_window: u64,
    max_tokens: Option<u64>,
    stream: bool,
    tool_use: bool,
    input: Vec<Modality>,
    output: Vec<Modality>,
    reasoning: bool,
    #[serde(default, deserialize_with = "load::present")]
    reasoning_required: Option<bool>,
    #[serde(default, deserialize_with = "load::present")]
    reasoning_efforts: Option<Vec<String>>,
    structured_output: bool,
    attachment: bool,
    temperature: bool,
    provider_compaction: Option<Protocol>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(from = "DeclaredCapabilities")]
#[non_exhaustive]
pub struct Capabilities {
    pub context_window: u64,
    pub max_tokens: Option<u64>,
    pub stream: bool,
    pub tool_use: bool,
    pub input: Vec<Modality>,
    pub output: Vec<Modality>,
    pub reasoning: bool,
    has_requirement: bool,
    has_efforts: bool,
    pub reasoning_required: bool,
    pub reasoning_efforts: Vec<String>,
    pub structured_output: bool,
    pub attachment: bool,
    pub temperature: bool,
    pub provider_compaction: Option<Protocol>,
}

impl From<DeclaredCapabilities> for Capabilities {
    fn from(v: DeclaredCapabilities) -> Self {
        // Destructure exhaustively so new declarations cannot be silently ignored.
        let DeclaredCapabilities {
            context_window,
            max_tokens,
            stream,
            tool_use,
            input,
            output,
            reasoning,
            reasoning_required,
            reasoning_efforts,
            structured_output,
            attachment,
            temperature,
            provider_compaction,
        } = v;
        Self {
            context_window,
            max_tokens,
            stream,
            tool_use,
            input,
            output,
            reasoning,
            has_requirement: reasoning_required.is_some(),
            has_efforts: reasoning_efforts.is_some(),
            reasoning_required: reasoning_required.unwrap_or_default(),
            reasoning_efforts: reasoning_efforts.unwrap_or_default(),
            structured_output,
            attachment,
            temperature,
            provider_compaction,
        }
    }
}
impl Capabilities {
    /// None means the binding does not say whether thinking is mandatory.
    pub fn reasoning_requirement(&self) -> Option<bool> {
        self.has_requirement.then_some(self.reasoning_required)
    }
    /// None means unknown. An empty slice means no selectable native levels.
    pub fn declared_efforts(&self) -> Option<&[String]> {
        self.has_efforts.then_some(&self.reasoning_efforts)
    }
}
/// Published rates per million tokens. Missing rates do not imply free usage.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct Pricing {
    pub currency: String,
    pub input: f64,
    pub output: f64,
    pub cache_read: Option<f64>,
    pub cache_write: Option<f64>,
}

#[derive(Debug, Default, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct Defaults {
    #[serde(default, alias = "maxTokens", deserialize_with = "load::present")]
    pub max_output_tokens: Option<u64>,
    #[serde(default, deserialize_with = "load::present")]
    pub reasoning_effort: Option<String>,
    #[serde(default, deserialize_with = "load::present")]
    pub temperature: Option<f64>,
    /// Suggested local context budget. Does not change the model's capacity.
    #[serde(default, deserialize_with = "load::present")]
    pub context_window: Option<u64>,
}

/// Only names of credential sources, never the credentials themselves.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Authentication {
    ApiKey {
        variables: Vec<String>,
        header: String,
        prefix: String,
    },
    OAuthBearer,
    Explicit,
}

// All siblings in one source agree on these endpoint declarations.
#[derive(Clone, PartialEq)]
struct EndpointFacts {
    protocol: Protocol,
    base_url: String,
    region: Option<String>,
    lane: Option<String>,
}

/// An immutable route with resolved model-specific defaults.
#[derive(Clone, PartialEq)]
pub struct Model {
    source: ModelSource,
    id: ModelId,
    endpoint: EndpointFacts,
    display_name: String,
    capabilities: Capabilities,
    defaults: Defaults,
    pricing: Option<Pricing>,
    upstream: String,
    auth: Authentication,
    pub(in crate::ai) transport: Option<load::Transport>,
}

impl fmt::Debug for Model {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Model")
            .field("id", &self.id)
            .field("protocol", &self.endpoint.protocol)
            .finish_non_exhaustive()
    }
}

impl Model {
    fn compatible_endpoint(&self, other: &Self) -> bool {
        self.source == other.source && self.endpoint == other.endpoint
    }

    /// Origin of this binding, independent of the model name and host authorization.
    pub fn source(&self) -> ModelSource {
        self.source
    }
    pub fn id(&self) -> &ModelId {
        &self.id
    }
    pub fn display_name(&self) -> &str {
        &self.display_name
    }
    pub fn capabilities(&self) -> &Capabilities {
        &self.capabilities
    }
    pub fn protocol(&self) -> Protocol {
        self.endpoint.protocol
    }
    pub fn defaults(&self) -> &Defaults {
        &self.defaults
    }
    pub fn pricing(&self) -> Option<&Pricing> {
        self.pricing.as_ref()
    }
    pub fn authentication(&self) -> &Authentication {
        &self.auth
    }
    pub fn upstream_id(&self) -> &str {
        &self.upstream
    }
    /// Declared URL. A runtime override needs independent authorization.
    pub fn base_url(&self) -> &str {
        &self.endpoint.base_url
    }
    /// Region declared by this route, not a guarantee of data residency.
    pub fn region(&self) -> Option<&str> {
        self.endpoint.region.as_deref()
    }
    /// Optional endpoint lane. Never used to disambiguate model selection.
    pub fn lane(&self) -> Option<&str> {
        self.endpoint.lane.as_deref()
    }
    pub fn is_builtin(&self) -> bool {
        self.transport.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CatalogError {
    InvalidSelector,
    NotFound,
    Ambiguous(Vec<ModelId>),
    InvalidCatalog,
    Duplicate(ModelId),
    EndpointConflict,
    InvalidData { line: usize, column: usize },
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSelector => f.write_str("模型标识格式错误"),
            Self::NotFound => f.write_str("目录中没有此模型绑定"),
            Self::Ambiguous(ids) => write!(f, "匹配到 {} 个端点，请使用完整模型标识", ids.len()),
            Self::InvalidCatalog => f.write_str("目录中存在无效的模型或端点声明"),
            Self::Duplicate(id) => write!(f, "重复的模型绑定 {id}"),
            Self::EndpointConflict => f.write_str("同一端点的来源、地址、协议、区域或通道冲突"),
            Self::InvalidData { line, column } => {
                write!(f, "目录格式错误（行 {line}，列 {column}）")
            }
        }
    }
}
impl std::error::Error for CatalogError {}

#[derive(Clone, Debug)]
pub struct Catalog(std::sync::Arc<[Model]>);

impl Catalog {
    /// Compiled-in catalog. Querying it never reads the environment.
    pub fn builtin() -> Result<Self, CatalogError> {
        static BUILTIN: OnceLock<Result<Catalog, CatalogError>> = OnceLock::new();
        BUILTIN.get_or_init(load::builtin).clone()
    }

    /// Validate a standalone, untrusted catalog. Requires explicit credentials at call time.
    pub fn from_json(input: &str) -> Result<Self, CatalogError> {
        Self::snapshot(load::external(input)?)
    }

    /// Return a new snapshot or fail atomically, leaving every previous lookup unchanged.
    pub fn with_json(&self, input: &str) -> Result<Self, CatalogError> {
        let additions = Self::validate_batch(load::external(input)?)?;
        for new in &additions {
            if self.get(&new.id).is_ok() {
                return Err(CatalogError::Duplicate(new.id.clone()));
            }
            // Explicit routes can only share an endpoint with compatible explicit
            // routes. Layered snapshots start without any Explicit routes, so the
            // first sibling suffices and unrelated mixed endpoints stay untouched.
            let endpoint = new.id.endpoint_key();
            let index = self.0.partition_point(|m| m.id.endpoint_key() < endpoint);
            if let Some(old) = self.0.get(index)
                && old.id.endpoint_key() == endpoint
                && !old.compatible_endpoint(new)
            {
                return Err(CatalogError::EndpointConflict);
            }
        }
        let mut models = Vec::with_capacity(self.0.len() + additions.len());
        models.extend_from_slice(&self.0);
        models.extend(additions);
        models.sort_unstable_by(|a, b| a.id.cmp(&b.id));
        Ok(Self(models.into()))
    }

    fn snapshot(models: Vec<Model>) -> Result<Self, CatalogError> {
        Ok(Self(Self::validate_batch(models)?.into()))
    }

    fn validate_batch(mut models: Vec<Model>) -> Result<Vec<Model>, CatalogError> {
        if models.is_empty() {
            return Err(CatalogError::InvalidCatalog);
        }
        models.sort_by(|a, b| a.id.cmp(&b.id));
        for pair in models.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            if a.id == b.id {
                return Err(CatalogError::Duplicate(b.id.clone()));
            }
            if a.id.endpoint_key() == b.id.endpoint_key() && !a.compatible_endpoint(b) {
                return Err(CatalogError::EndpointConflict);
            }
        }
        Ok(models)
    }

    /// Ascending by provider, endpoint, model (case-sensitive).
    pub fn models(&self) -> impl ExactSizeIterator<Item = &Model> {
        self.0.iter()
    }

    /// Restore saved state only by exact identity.
    pub fn get(&self, id: &ModelId) -> Result<&Model, CatalogError> {
        self.0
            .binary_search_by(|m| m.id.cmp(id))
            .map(|index| &self.0[index])
            .map_err(|_| CatalogError::NotFound)
    }

    /// Accept an exact ID or a unique provider:model or provider/model.
    pub fn resolve(&self, selector: &str) -> Result<&Model, CatalogError> {
        if selector.matches(':').count() >= 2 {
            return self.get(&selector.parse()?);
        }
        let (provider, model) = selector
            .split_once([':', '/'])
            .ok_or(CatalogError::InvalidSelector)?;
        if !valid_id(provider) || !valid_id(model) {
            return Err(CatalogError::InvalidSelector);
        }
        let mut matches = self
            .models()
            .filter(|m| m.id.provider == provider && m.id.model == model);
        let first = matches.next().ok_or(CatalogError::NotFound)?;
        let Some(second) = matches.next() else {
            return Ok(first);
        };
        let candidates = [first, second]
            .into_iter()
            .chain(matches)
            .map(|m| m.id.clone())
            .collect();
        Err(CatalogError::Ambiguous(candidates))
    }
}

#[cfg(test)]
mod audit;
