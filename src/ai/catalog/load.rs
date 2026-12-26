//! Separate parsers keep untrusted input from constructing trusted routes.
use super::*;
use CatalogError::InvalidCatalog as Invalid;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Overlay {
    bindings: Vec<Binding>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Binding {
    id: String,
    base_url: String,
    #[serde(default, deserialize_with = "endpoint_label")]
    region: Option<String>,
    #[serde(default, deserialize_with = "endpoint_label")]
    lane: Option<String>,
    display_name: String,
    protocol: Protocol,
    capabilities: Capabilities,
    upstream_id: Option<String>,
    pricing: Option<Pricing>,
    #[serde(default)]
    defaults: Defaults,
}

// Missing means unspecified. Explicit null, empty or malformed labels are errors.
fn endpoint_label<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    let label = String::deserialize(d)?;
    if !valid_id(&label) {
        return Err(serde::de::Error::custom("invalid endpoint label"));
    }
    Ok(Some(label))
}

fn parse<T: serde::de::DeserializeOwned>(data: &str) -> Result<T, CatalogError> {
    serde_json::from_str(data).map_err(|error| CatalogError::InvalidData {
        line: error.line(),
        column: error.column(),
    })
}

pub(super) fn external(input: &str) -> Result<Vec<Model>, CatalogError> {
    let overlay: Overlay = parse(input)?;
    if overlay.bindings.is_empty() {
        return Err(Invalid);
    }
    overlay
        .bindings
        .into_iter()
        .map(|b| {
            let id: ModelId = b.id.parse().map_err(|_| Invalid)?;
            Model {
                source: ModelSource::Explicit,
                upstream: b.upstream_id.unwrap_or_else(|| id.model.clone()),
                id,
                endpoint: EndpointFacts {
                    protocol: b.protocol,
                    base_url: b.base_url,
                    region: b.region,
                    lane: b.lane,
                },
                display_name: b.display_name,
                capabilities: b.capabilities,
                defaults: b.defaults,
                pricing: b.pricing,
                auth: Authentication::Explicit,
                transport: None,
            }
            .validated()
        })
        .collect()
}

fn valid_label(s: &str) -> bool {
    !s.trim().is_empty() && !s.chars().any(char::is_control)
}

fn valid_url(s: &str) -> bool {
    let Ok(url) = url::Url::parse(s) else {
        return false;
    };
    s.starts_with("https://")
        && !s.starts_with("https:///")
        && url.has_host()
        && !s.contains(['@', '\\', '#', '?'])
        && !s.contains(char::is_whitespace)
        && !s.chars().any(char::is_control)
        && url.username().is_empty()
        && url.password().is_none()
}

impl Model {
    fn validated(self) -> Result<Self, CatalogError> {
        let cap = &self.capabilities;
        let limit = cap.max_tokens.unwrap_or(cap.context_window);
        if !valid_url(self.base_url())
            || !valid_label(&self.display_name)
            || !valid_label(&self.upstream)
            || limit == 0
            || limit > cap.context_window
            || cap.input.is_empty()
            || cap.output.is_empty()
            || cap
                .provider_compaction
                .is_some_and(|api| api != self.protocol() || api != Protocol::OpenAiResponses)
            || (!cap.reasoning && (cap.reasoning_required || !cap.reasoning_efforts.is_empty()))
            || cap.reasoning_efforts.iter().any(|s| !valid_id(s))
            || self
                .defaults
                .max_output_tokens
                .is_some_and(|n| n == 0 || n > limit)
            || self
                .defaults
                .reasoning_effort
                .as_ref()
                .is_some_and(|s| !cap.reasoning_efforts.contains(s))
        {
            return Err(Invalid);
        }
        if let Some(p) = &self.pricing
            && (p.currency.len() != 3
                || !p.currency.bytes().all(|b| b.is_ascii_uppercase())
                || [Some(p.input), Some(p.output), p.cache_read, p.cache_write]
                    .into_iter()
                    .flatten()
                    .any(|n| !n.is_finite() || n < 0.0))
        {
            return Err(Invalid);
        }
        Ok(self)
    }
}

// Only data/models.json may supply static headers, env names and protocol hints.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Credentials {
    kind: String,
    header: String,
    prefix: String,
    api_key_env: Option<String>,
    #[serde(default)]
    api_key_envs: Vec<String>,
}

impl Credentials {
    fn parse(&self) -> Result<Authentication, CatalogError> {
        let keys: Vec<_> = self
            .api_key_env
            .iter()
            .chain(&self.api_key_envs)
            .cloned()
            .collect();
        match self.kind.as_str() {
            "apiKey" if !keys.is_empty() => Ok(Authentication::ApiKey {
                variables: keys,
                header: self.header.clone(),
                prefix: self.prefix.clone(),
            }),
            "oauth"
                if keys.is_empty()
                    && self.header == "Authorization"
                    && self.prefix == "Bearer " =>
            {
                Ok(Authentication::OAuthBearer)
            }
            _ => Err(Invalid),
        }
    }
}

#[derive(Deserialize)]
struct Builtin {
    providers: BTreeMap<String, Provider>,
}
#[derive(Deserialize)]
struct Provider {
    auth: Option<Credentials>,
    endpoints: BTreeMap<String, Endpoint>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Endpoint {
    api: Protocol,
    base_url: String,
    #[serde(default, deserialize_with = "endpoint_label")]
    region: Option<String>,
    #[serde(default, deserialize_with = "endpoint_label")]
    lane: Option<String>,
    base_url_env: Option<String>,
    auth: Option<Credentials>,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    adapter: BTreeMap<String, serde_json::Value>,
    models: BTreeMap<String, Entry>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    display_name: String,
    capabilities: Capabilities,
    #[serde(default)]
    defaults: Defaults,
    pricing: Option<Pricing>,
    #[serde(default)]
    adapter: BTreeMap<String, serde_json::Value>,
}

#[derive(Clone, PartialEq)]
pub(in crate::ai) struct Transport {
    pub(in crate::ai) base_url_env: Option<String>,
    pub(in crate::ai) headers: BTreeMap<String, String>,
    pub(in crate::ai) adapter: BTreeMap<String, serde_json::Value>,
}

impl Transport {
    pub(super) fn validate(&self, api: Protocol) -> Result<(), CatalogError> {
        use Protocol::*;
        if self.base_url_env.as_deref().is_some_and(|s| !valid_id(s))
            || self.headers.keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "originator" | "OpenAI-Beta" | "anthropic-version"
                )
            })
        {
            return Err(Invalid);
        }
        for (key, v) in &self.adapter {
            let ok = match (api, key.as_str()) {
                (OpenAiResponses | OpenAiCompletions, "developerRole")
                | (OpenAiResponses | AnthropicMessages, "longCacheRetention")
                | (OpenAiResponses, "maxOutputTokens" | "promptCacheKey")
                | (
                    OpenAiCompletions,
                    "store"
                    | "streamingUsage"
                    | "strictSchema"
                    | "reasoningEffort"
                    | "assistantReasoningContent",
                )
                | (AnthropicMessages, "fineGrainedTools" | "interleavedThinking") => v.is_boolean(),
                (OpenAiCompletions, "reasoningFormat") => {
                    matches!(v.as_str(), Some("deepseek" | "moonshot" | "openai"))
                }
                (OpenAiCompletions, "maxOutputTokensField") => {
                    matches!(v.as_str(), Some("max_tokens" | "max_completion_tokens"))
                }
                (AnthropicMessages, "thinkingMode") => v == "adaptive",
                _ => false,
            };
            if !ok {
                return Err(Invalid);
            }
        }
        Ok(())
    }
}

pub(super) fn builtin() -> Result<Catalog, CatalogError> {
    let data: Builtin = parse(include_str!("../../../data/models.json"))?;
    let mut models = Vec::new();
    for (provider, p) in data.providers {
        for (endpoint, e) in p.endpoints {
            let auth = e
                .auth
                .as_ref()
                .or(p.auth.as_ref())
                .ok_or(Invalid)?
                .parse()?;
            for (upstream, entry) in e.models {
                let id = format!("{provider}:{endpoint}:{upstream}").parse()?;
                let mut adapter = e.adapter.clone();
                adapter.extend(entry.adapter);
                let transport = Transport {
                    adapter,
                    headers: e.headers.clone(),
                    base_url_env: e.base_url_env.clone(),
                };
                transport.validate(e.api)?;
                let model = Model {
                    source: ModelSource::Builtin,
                    id,
                    display_name: entry.display_name,
                    capabilities: entry.capabilities,
                    defaults: entry.defaults,
                    pricing: entry.pricing,
                    endpoint: EndpointFacts {
                        protocol: e.api,
                        base_url: e.base_url.clone(),
                        region: e.region.clone(),
                        lane: e.lane.clone(),
                    },
                    auth: auth.clone(),
                    upstream,
                    transport: Some(transport),
                }
                .validated()?;
                models.push(model);
            }
        }
    }
    Catalog::snapshot(models)
}
