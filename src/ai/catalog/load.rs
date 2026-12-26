//! Separate parsers keep untrusted input from constructing trusted routes.
use super::*;
use CatalogError::InvalidCatalog as Invalid;
use serde::de::{MapAccess, Visitor, value::MapAccessDeserializer};
use std::collections::BTreeMap;
use std::{fmt, marker::PhantomData};

// A catalog record has named fields. Feed its original map directly to the
// derived visitor so duplicate keys and JSON byte positions stay observable.
#[derive(Default)]
struct Object<T>(T);
struct Maps<T>(PhantomData<T>);

impl<'de, T: Deserialize<'de>> Visitor<'de> for Maps<T> {
    type Value = Object<T>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("named fields")
    }
    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        T::deserialize(MapAccessDeserializer::new(map)).map(Object)
    }
}
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: serde::Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        input.deserialize_map(Maps(PhantomData))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Overlay {
    bindings: Vec<Object<Binding>>,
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
    capabilities: Object<Capabilities>,
    #[serde(default, deserialize_with = "present")]
    upstream_id: Option<String>,
    pricing: Option<Object<Pricing>>,
    #[serde(default)]
    defaults: Object<Defaults>,
}

// Validate inside the JSON visitor while the deserializer still points at
// the string. Delaying the error until the surrounding map can shift its line.
struct CheckedText(fn(&str) -> bool);

impl serde::de::Visitor<'_> for CheckedText {
    type Value = String;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a valid catalog label")
    }

    fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<String, E> {
        if (self.0)(value) {
            Ok(value.to_owned())
        } else {
            Err(E::custom("invalid catalog label"))
        }
    }
}

fn endpoint_label<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    d.deserialize_str(CheckedText(valid_id)).map(Some)
}

fn description<'de, D: serde::Deserializer<'de>>(d: D) -> Result<(), D::Error> {
    d.deserialize_str(CheckedText(valid_label)).map(drop)
}

fn parse<T: serde::de::DeserializeOwned>(data: &str) -> Result<T, CatalogError> {
    serde_json::from_str::<Object<T>>(data)
        .map(|Object(value)| value)
        .map_err(|error| CatalogError::InvalidData {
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
        .map(|Object(b)| {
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
                capabilities: b.capabilities.0,
                defaults: b.defaults.0,
                pricing: b.pricing.map(|Object(price)| price),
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

impl Defaults {
    // Check each layer before inheritance, even if every value will be replaced.
    fn validate_fields(&self) -> Result<(), CatalogError> {
        if self.context_window == Some(0)
            || self.max_output_tokens == Some(0)
            || self.temperature.is_some_and(|t| !(0.0..=2.0).contains(&t))
            || self
                .reasoning_effort
                .as_deref()
                .is_some_and(|s| !valid_id(s))
        {
            return Err(Invalid);
        }
        Ok(())
    }

    fn inherit(self, endpoint: &Self) -> Self {
        Self {
            max_output_tokens: self.max_output_tokens.or(endpoint.max_output_tokens),
            reasoning_effort: self
                .reasoning_effort
                .or_else(|| endpoint.reasoning_effort.clone()),
            temperature: self.temperature.or(endpoint.temperature),
            context_window: self.context_window.or(endpoint.context_window),
        }
    }
}

fn repeats<T: Eq + std::hash::Hash>(items: &[T]) -> bool {
    let mut seen = std::collections::HashSet::new();
    items.iter().any(|item| !seen.insert(item))
}

impl Model {
    fn validated(self) -> Result<Self, CatalogError> {
        let cap = &self.capabilities;
        if repeats(&cap.input) || repeats(&cap.output) || repeats(&cap.reasoning_efforts) {
            return Err(Invalid);
        }
        self.defaults.validate_fields()?;
        let limit = cap.max_tokens.unwrap_or(cap.context_window);
        let window = self.defaults.context_window.unwrap_or(cap.context_window);
        if !valid_url(self.base_url())
            || !valid_label(&self.display_name)
            || !valid_label(&self.upstream)
            || limit == 0
            || limit > cap.context_window
            || window > cap.context_window
            || (self.defaults.temperature.is_some() && !cap.temperature)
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
                .is_some_and(|n| n > limit.min(window))
            || self.defaults.reasoning_effort.as_ref().is_some_and(|s| {
                !cap.reasoning_efforts.contains(s) || (cap.reasoning_required && s == "none")
            })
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

// Missing and explicitly null are different declarations.
pub(super) fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

// Serde checks duplicate struct fields. Dynamic names also need duplicate checks.
fn unique<'de, D, T>(d: D) -> Result<BTreeMap<String, T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Entries<T>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for Entries<T> {
        type Value = BTreeMap<String, T>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a mapping with unique names")
        }

        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut input: A,
        ) -> Result<Self::Value, A::Error> {
            let mut result = BTreeMap::new();
            while let Some((key, value)) = input.next_entry()? {
                if result.insert(key, value).is_some() {
                    return Err(serde::de::Error::custom("duplicate name"));
                }
            }
            Ok(result)
        }
    }
    d.deserialize_map(Entries(std::marker::PhantomData))
}

fn env_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .enumerate()
            .all(|(i, b)| b == b'_' || b.is_ascii_alphabetic() || (i > 0 && b.is_ascii_digit()))
}

// Only data/models.json may supply static headers, env names and protocol hints.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Credentials {
    kind: String,
    header: String,
    prefix: String,
    #[serde(default, deserialize_with = "present")]
    api_key_env: Option<String>,
    #[serde(default, deserialize_with = "present")]
    api_key_envs: Option<Vec<String>>,
}

impl Credentials {
    fn parse(self) -> Result<Authentication, CatalogError> {
        let bearer = self.header == "Authorization" && self.prefix == "Bearer ";
        let api_key = self.header == "x-api-key" && self.prefix.is_empty();
        let variables = match (self.kind.as_str(), self.api_key_env, self.api_key_envs) {
            ("oauth", None, None) if bearer => return Ok(Authentication::OAuthBearer),
            ("apiKey", Some(name), None) => vec![name],
            ("apiKey", None, Some(names)) if !names.is_empty() => names,
            _ => return Err(Invalid),
        };
        let mut seen = std::collections::BTreeSet::new();
        if !(bearer || api_key)
            || variables
                .iter()
                .any(|name| !env_name(name) || !seen.insert(name))
        {
            return Err(Invalid);
        }
        Ok(Authentication::ApiKey {
            variables,
            header: self.header,
            prefix: self.prefix,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Builtin {
    #[serde(deserialize_with = "unique")]
    providers: BTreeMap<String, Object<Provider>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Provider {
    #[serde(default, rename = "displayName", deserialize_with = "description")]
    _name: (),
    #[serde(default, rename = "website", deserialize_with = "description")]
    _website: (),
    #[serde(default, deserialize_with = "present")]
    auth: Option<Object<Credentials>>,
    #[serde(deserialize_with = "unique")]
    endpoints: BTreeMap<String, Object<Endpoint>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Endpoint {
    #[serde(default, rename = "displayName", deserialize_with = "description")]
    _name: (),
    #[serde(default, rename = "docs", deserialize_with = "description")]
    _docs: (),
    #[serde(default, rename = "preferred", deserialize_with = "present")]
    _preferred: Option<bool>,
    #[serde(default)]
    defaults: Object<Defaults>,
    api: Protocol,
    base_url: String,
    #[serde(default, deserialize_with = "endpoint_label")]
    region: Option<String>,
    #[serde(default, deserialize_with = "endpoint_label")]
    lane: Option<String>,
    #[serde(default, deserialize_with = "present")]
    base_url_env: Option<String>,
    #[serde(default, deserialize_with = "present")]
    auth: Option<Object<Credentials>>,
    #[serde(default, deserialize_with = "unique")]
    headers: BTreeMap<String, String>,
    #[serde(deserialize_with = "unique")]
    adapter: BTreeMap<String, serde_json::Value>,
    #[serde(deserialize_with = "unique")]
    models: BTreeMap<String, Object<Entry>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Entry {
    #[serde(default, rename = "family", deserialize_with = "description")]
    _family: (),
    #[serde(default, rename = "knowledge", deserialize_with = "description")]
    _knowledge: (),
    #[serde(default, rename = "alias", deserialize_with = "description")]
    _alias: (),
    #[serde(default, rename = "lastUpdated", deserialize_with = "description")]
    _updated: (),
    #[serde(default, deserialize_with = "present")]
    upstream_id: Option<String>,
    #[serde(default, deserialize_with = "present")]
    auth: Option<Object<Credentials>>,
    display_name: String,
    capabilities: Object<Capabilities>,
    #[serde(default)]
    defaults: Object<Defaults>,
    pricing: Option<Object<Pricing>>,
    #[serde(default, deserialize_with = "unique")]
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
        if self.base_url_env.as_deref().is_some_and(|s| !env_name(s))
            || self.headers.values().any(|v| {
                v.is_empty() || v.trim() != v || !v.bytes().all(|b| (32..=126).contains(&b))
            })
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
    trusted(include_str!("../../../data/models.json"))
}

fn trusted(input: &str) -> Result<Catalog, CatalogError> {
    let data: Builtin = parse(input)?;
    let mut models = Vec::new();
    for (provider, Object(p)) in data.providers {
        if p.endpoints.is_empty() {
            return Err(Invalid);
        }
        let provider_auth = p
            .auth
            .map(|Object(auth)| auth.parse())
            .transpose()?
            .unwrap_or(Authentication::Explicit);
        for (endpoint, Object(e)) in p.endpoints {
            if e.models.is_empty() {
                return Err(Invalid);
            }
            let Object(defaults) = e.defaults;
            defaults.validate_fields()?;
            let override_auth = e.auth.map(|Object(auth)| auth.parse()).transpose()?;
            let endpoint_auth = override_auth.as_ref().unwrap_or(&provider_auth);
            let endpoint_transport = Transport {
                adapter: e.adapter,
                headers: e.headers,
                base_url_env: e.base_url_env,
            };
            endpoint_transport.validate(e.api)?;
            for (local, Object(entry)) in e.models {
                let auth = entry
                    .auth
                    .map(|Object(auth)| auth.parse())
                    .transpose()?
                    .unwrap_or_else(|| endpoint_auth.clone());
                let id = format!("{provider}:{endpoint}:{local}").parse()?;
                let mut transport = endpoint_transport.clone();
                transport.adapter.extend(entry.adapter);
                transport.validate(e.api)?;
                let model = Model {
                    source: ModelSource::Builtin,
                    id,
                    display_name: entry.display_name,
                    capabilities: entry.capabilities.0,
                    defaults: entry.defaults.0.inherit(&defaults),
                    pricing: entry.pricing.map(|Object(price)| price),
                    endpoint: EndpointFacts {
                        protocol: e.api,
                        base_url: e.base_url.clone(),
                        region: e.region.clone(),
                        lane: e.lane.clone(),
                    },
                    auth,
                    upstream: entry.upstream_id.unwrap_or(local),
                    transport: Some(transport),
                }
                .validated()?;
                models.push(model);
            }
        }
    }
    Catalog::snapshot(models)
}

#[cfg(test)]
mod auth_tests;

#[cfg(test)]
mod default_tests;

#[cfg(test)]
mod validation_tests;

#[cfg(test)]
mod object_tests;
