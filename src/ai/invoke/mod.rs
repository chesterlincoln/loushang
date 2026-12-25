//! Transport-independent asynchronous calls, validated messages and bounded streams.
use super::{Model, ModelId};
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
pub use tokio_util::sync::CancellationToken as Cancellation;

#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Message {
    User(String),
    UserContent(Vec<Content>),
    Assistant(Box<Reply>),
    Tool {
        id: String,
        content: String,
        failed: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Content {
    Text(String),
    Image { media_type: String, bytes: Vec<u8> },
    Attachment { media_type: String, bytes: Vec<u8> },
}

#[derive(Default, Clone)]
pub struct Context {
    pub system: Option<String>,
    pub messages: Vec<Message>,
    pub tools: Vec<Tool>,
}

impl Context {
    pub fn user(text: impl Into<String>) -> Self {
        Self {
            messages: vec![Message::User(text.into())],
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Stop {
    Complete,
    Length,
    ToolUse,
}

#[derive(Clone, Debug, Default, PartialEq)]
/// Partial snapshots. Present fields replace previous totals. Output includes reasoning.
pub struct Usage {
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub reasoning: Option<u64>,
    pub cache_read: Option<u64>,
    pub cache_write: Option<u64>,
    pub total: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Reply {
    pub model: ModelId,
    pub text: String,
    pub reasoning: String,
    pub calls: Vec<ToolCall>,
    pub usage: Usage,
    pub stop: Stop,
    pub cost: Option<Cost>,
    pub repairs: usize,
    pub images: Vec<Content>,
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Event {
    Text(String),
    Reasoning(String),
    Image(Content),
    ToolFragment { index: u32, arguments: String },
    Usage(Usage),
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum CallError {
    InvalidInput,
    Unsupported,
    Authentication,
    Unavailable,
    Timeout,
    IdleTimeout,
    Cancelled,
    Protocol,
    InvalidOutput,
    Truncated,
    Recording,
    Limit,
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for CallError {}

pub struct StructuredReply {
    pub value: Value,
    pub reply: Reply,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cost {
    pub currency: String,
    pub input: f64,
    pub output: f64,
    pub cache_read: f64,
    pub cache_write: f64,
    pub total: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum ToolChoice {
    #[default]
    Auto,
    None,
    Required,
    Named(String),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Reasoning {
    #[default]
    Default,
    Disabled,
    Enabled,
    Effort(String),
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Pairing {
    #[default]
    Strict,
    DropUnpaired,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CacheRetention {
    Short,
    Long,
}

#[derive(Default, Clone)]
pub struct Generation {
    pub max_output_tokens: Option<u64>,
    pub temperature: Option<f64>,
    pub reasoning: Reasoning,
    pub tool_choice: ToolChoice,
    pub cache_key: Option<String>,
    pub cache_retention: Option<CacheRetention>,
}

pub struct Prepared<'a> {
    pub call_id: &'a str,
    pub attempt: u16,
    pub model: &'a ModelId,
    pub body: &'a Value,
}

#[async_trait::async_trait]
pub trait Recorder: Send + Sync {
    async fn record(&self, request: Prepared<'_>) -> Result<(), CallError>;
    /// Notification only. Must not block, fail or initiate retries.
    fn finished(&self, _outcome: Outcome<'_>) {}
}

pub struct Outcome<'a> {
    pub call_id: &'a str,
    pub attempts: u16,
    pub result: Result<Stop, CallError>,
    pub usage: &'a Usage,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trace {
    pub call_id: String,
    pub attempt: u16,
    pub stage: Stage,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stage {
    Preparing,
    Sending,
    Retry,
    Finished(Result<Stop, CallError>),
}

#[derive(Clone)]
pub struct CallOptions {
    pub cancellation: Cancellation,
    pub timeout: Duration,
    pub idle_timeout: Duration,
    pub max_attempts: u16,
    pub generation: Generation,
    pub pairing: Pairing,
    pub recorder: Option<Arc<dyn Recorder>>,
    pub trace: Option<tokio::sync::mpsc::Sender<Trace>>,
    pub adapter: Option<Arc<dyn Adapter>>,
}

impl Default for CallOptions {
    fn default() -> Self {
        Self {
            cancellation: Cancellation::new(),
            timeout: Duration::from_secs(120),
            idle_timeout: Duration::from_secs(30),
            max_attempts: 1,
            generation: Generation::default(),
            pairing: Pairing::Strict,
            recorder: None,
            trace: None,
            adapter: None,
        }
    }
}

impl CallOptions {
    pub fn with_adapter(adapter: impl Adapter + 'static) -> Self {
        Self {
            adapter: Some(Arc::new(adapter)),
            ..Self::default()
        }
    }
}

pub struct Request<'a> {
    pub model: &'a Model,
    pub context: &'a Context,
    pub generation: &'a Generation,
    pub streaming: bool,
    pub schema: Option<&'a Value>,
}

#[derive(Clone, Debug)]
pub enum Part {
    Text(String),
    Reasoning(String),
    Image(Content),
    ToolStart {
        index: u32,
        id: String,
        name: String,
    },
    Arguments {
        index: u32,
        fragment: String,
    },
    Usage(Usage),
    End(Stop),
}

#[async_trait::async_trait]
pub trait Adapter: Send + Sync {
    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError>;
    async fn send(&self, prepared: &Value, out: &Output) -> Result<(), CallError>;
}

mod assemble;
mod runtime;
mod validate;
pub use runtime::{Output, ReplyStream, complete, complete_structured, stream};

impl From<Reply> for Message {
    fn from(reply: Reply) -> Self {
        Self::Assistant(Box::new(reply))
    }
}

// Only structured requests populate value. Validation precedes outcome notification.
struct Answer {
    reply: Reply,
    value: Value,
}
