//! Prototype: one immutable in-memory snapshot, no network or credentials.
use std::{fmt, str::FromStr};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Protocol {
    OpenAiCompletions,
    OpenAiResponses,
    AnthropicMessages,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ModelId {
    provider: String,
    endpoint: String,
    model: String,
}

impl ModelId {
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

#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Capabilities {
    pub context_window: u64,
    pub stream: bool,
    pub tool_use: bool,
}

#[derive(Debug, Clone)]
pub struct Model {
    id: ModelId,
    protocol: Protocol,
    display_name: String,
    capabilities: Capabilities,
}

impl Model {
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
        self.protocol
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CatalogError {
    InvalidSelector,
    NotFound,
    Ambiguous(Vec<ModelId>),
    InvalidCatalog,
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSelector => f.write_str("模型标识格式错误"),
            Self::NotFound => f.write_str("目录中没有此模型绑定"),
            Self::Ambiguous(options) => {
                write!(f, "匹配到 {} 个端点，请使用完整模型标识", options.len())
            }
            Self::InvalidCatalog => f.write_str("模型目录无效"),
        }
    }
}

impl std::error::Error for CatalogError {}

pub struct Catalog(Vec<Model>);

impl Catalog {
    pub fn builtin() -> Result<Self, CatalogError> {
        use Protocol::*;
        let rows = [
            (
                "deepseek",
                "openai-completions",
                "deepseek-v4-pro",
                OpenAiCompletions,
            ),
            (
                "kimi-code",
                "kimi-code-anthropic",
                "kimi-for-coding",
                AnthropicMessages,
            ),
            (
                "kimi-code",
                "kimi-code-openai",
                "kimi-for-coding",
                OpenAiCompletions,
            ),
        ];
        let mut models: Vec<_> = rows
            .into_iter()
            .rev()
            .map(|(p, e, m, protocol)| Model {
                id: ModelId {
                    provider: p.into(),
                    endpoint: e.into(),
                    model: m.into(),
                },
                protocol,
                display_name: m.into(),
                capabilities: Capabilities {
                    context_window: 1000000,
                    stream: true,
                    tool_use: true,
                },
            })
            .collect();
        models.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(Self(models))
    }

    pub fn models(&self) -> impl Iterator<Item = &Model> {
        self.0.iter()
    }

    pub fn get(&self, id: &ModelId) -> Result<&Model, CatalogError> {
        self.models()
            .find(|m| m.id == *id)
            .ok_or(CatalogError::NotFound)
    }

    pub fn resolve(&self, selector: &str) -> Result<&Model, CatalogError> {
        let fields: Vec<_> = selector.split([':', '/']).collect();
        if fields.iter().any(|s| !valid_id(s)) {
            return Err(CatalogError::InvalidSelector);
        }
        let (provider, endpoint, model) = match fields.as_slice() {
            [p, m] => (*p, None, *m),
            [p, e, m] if !selector.contains('/') => (*p, Some(*e), *m),
            _ => return Err(CatalogError::InvalidSelector),
        };
        let found: Vec<_> = self
            .models()
            .filter(|m| {
                m.id.provider == provider
                    && m.id.model == model
                    && endpoint.is_none_or(|e| m.id.endpoint == e)
            })
            .collect();
        match found.as_slice() {
            [] => Err(CatalogError::NotFound),
            [only] => Ok(*only),
            _ => Err(CatalogError::Ambiguous(
                found.iter().map(|m| m.id.clone()).collect(),
            )),
        }
    }
}
