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

#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub enum Message {
    /// Host-approved visible history, with no implied provenance, stop or tools.
    /// Keep its original position, normally before the next user message.
    AssistantText(String),
    User(String),
    UserContent(Vec<Content>),
    Assistant(Box<Reply>),
    Tool {
        id: String,
        content: String,
        failed: bool,
    },
}

impl std::fmt::Debug for Message {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::AssistantText(_) => "AssistantText(..)",
            Self::User(_) => "User(..)",
            Self::UserContent(_) => "UserContent(..)",
            Self::Assistant(_) => "Assistant(..)",
            Self::Tool { .. } => "Tool{..}",
        })
    }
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
/// Cumulative counters. Present fields replace previous values, never sum events.
/// Output includes reasoning. A missing component is not a measured zero.
pub struct Usage {
    /// Excludes known cache hits. Chat and Responses report gross input here
    /// until cache_read is known, so a later update may decrease this count.
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub reasoning: Option<u64>,
    pub cache_read: Option<u64>,
    pub cache_write: Option<u64>,
    /// Provider-supplied total, if present. Not an SDK estimate.
    pub total: Option<u64>,
}

// A private snapshot of the assistant fields used to construct future requests.
// No recursive Reply, credentials, accounting or caller-controlled provenance.
#[derive(PartialEq)]
struct ReasoningOrigin {
    binding: Model,
    reasoning: String,
    text: String,
    calls: Vec<ToolCall>,
    images: Vec<Content>,
    stop: Stop,
}

/// A reply with an internal origin for private reasoning. Equality includes
/// that origin, while debug formatting omits message content and binding details.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct Reply {
    source: (ModelId, crate::ai::Protocol),
    reasoning_origin: Option<Arc<ReasoningOrigin>>,
    /// Editable label. Use [Self::origin] to inspect the model chosen at generation.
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

impl std::fmt::Debug for Reply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reply")
            .field("model", &self.model)
            .field("stop", &self.stop)
            .field("usage", &self.usage)
            .field("repairs", &self.repairs)
            .finish_non_exhaustive()
    }
}

impl Reply {
    /// Immutable identity and protocol selected for the request. This does not
    /// authenticate an adapter or prove that the public contents are unedited.
    pub fn origin(&self) -> (&ModelId, crate::ai::Protocol) {
        (&self.source.0, self.source.1)
    }
    fn capture_origin(mut self, model: &Model) -> Self {
        if !self.reasoning.is_empty() {
            self.reasoning_origin = Some(Arc::new(ReasoningOrigin {
                binding: model.clone(),
                reasoning: self.reasoning.clone(),
                text: self.text.clone(),
                calls: self.calls.clone(),
                images: self.images.clone(),
                stop: self.stop,
            }));
        }
        self
    }

    fn restrict_reasoning(&mut self, model: &Model) {
        if !self.may_replay_reasoning(model) {
            self.reasoning = String::new();
            self.reasoning_origin = None;
        }
    }

    pub(in crate::ai) fn may_replay_reasoning(&self, model: &Model) -> bool {
        self.model == *model.id()
            && self.reasoning_origin.as_deref().is_some_and(|origin| {
                origin.binding == *model
                    && origin.reasoning == self.reasoning
                    && origin.text == self.text
                    && origin.calls == self.calls
                    && origin.images == self.images
                    && origin.stop == self.stop
            })
    }
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Event {
    Text(String),
    Reasoning(String),
    Image(Content),
    /// Tentative identity for subsequent fragments, scoped to this stream.
    /// Never execute or approve from events. Confirm with ReplyStream::finish.
    ToolStarted {
        index: u32,
        id: String,
        name: String,
    },
    /// Unverified JSON fragment. Match by index, not arrival order.
    ToolFragment {
        index: u32,
        arguments: String,
    },
    Usage(Usage),
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum CallError {
    InvalidInput,
    Unsupported,
    Authentication,
    /// A temporary refusal. Only retryable before any part and within the attempt limit.
    Unavailable,
    /// Delivery or completion at the remote service could not be confirmed. Never auto-retry.
    OutcomeUnknown,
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

impl Generation {
    // Called by both SDK preflight and direct HTTP request previews.
    pub(in crate::ai) fn validate_numbers(&self, model: &Model) -> Result<(), CallError> {
        let caps = model.capabilities();
        let limit = caps.max_tokens.unwrap_or(caps.context_window);
        if self.temperature.is_some_and(|t| !(0.0..=2.0).contains(&t))
            || self.max_output_tokens.is_some_and(|n| n == 0 || n > limit)
        {
            return Err(CallError::InvalidInput);
        }
        Ok(())
    }
}

pub struct Prepared<'a> {
    pub call_id: &'a str,
    pub attempt: u16,
    pub model: &'a ModelId,
    pub body: &'a Value,
}

/// Trusted pre-send policy. Install only with permission to inspect the
/// full logical request and provider payload, including private history.
/// Keep both out of traces and logs. Prepared does not prove delivery.
#[async_trait::async_trait]
pub trait Recorder: Send + Sync {
    async fn record(&self, request: Prepared<'_>) -> Result<(), CallError>;
    /// For each attempt still eligible to send, inspect the same validated
    /// input as Adapter::prepare and the JSON it produced. Cancellation or
    /// timeout can skip or drop this future, even after a partial commit.
    /// The default delegates to record. Overrides own the whole decision,
    /// including any previous policy. Return Ok only after required commits.
    async fn record_attempt(
        &self,
        _logical: Request<'_>,
        prepared: Prepared<'_>,
    ) -> Result<(), CallError> {
        self.record(prepared).await
    }

    /// Notification only. Must not block, fail or initiate retries.
    fn finished(&self, _outcome: Outcome<'_>) {}

    /// One terminal notification for the original call, including stream drop.
    /// Slot zero is attempt one. The slice has exactly `outcome.attempts` entries.
    /// A planned retry does not count. Preflight and initial prepare failures
    /// before startup have no notification. Missing evidence stays unknown.
    ///
    /// The default calls [Self::finished] once. Overrides own all notification
    /// duties. Decorators must forward this method to preserve observations.
    /// Qualify the trait when an extension uses the same name. Do not block,
    /// fail or retry. Receiving this callback does not establish durable storage,
    /// worker termination or permission to resume.
    fn finished_with_transport(&self, outcome: Outcome<'_>, _attempts: &[Transport]) {
        self.finished(outcome);
    }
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
    /// Opt in only when assistant excerpts are preserved. Must be side-effect free.
    fn supports_assistant_text(&self) -> bool {
        false
    }

    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError>;
    /// Perform one transmission. Report uncertain delivery as OutcomeUnknown.
    /// Unavailable permits the SDK to retry before the first part, if opted in.
    /// Do not follow redirects, start detached jobs or retry internally.
    async fn send(&self, prepared: &Value, out: &Output) -> Result<(), CallError>;
}

mod assemble;
mod monitor;
pub use monitor::{CallMonitor, CallSnapshot, RetryPlan};
mod content;
mod control;
pub use control::ResolvedReasoning;
mod runtime;
mod transport;
pub use transport::Transport;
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

#[cfg(test)]
mod history_tests {
    use super::*;
    use crate::ai::Catalog;
    use serde_json::json;

    #[test]
    fn provenance_is_shared_and_untrusted_or_changed_history_cannot_replay() {
        let catalog = Catalog::builtin().unwrap();
        let model = catalog.resolve("deepseek/deepseek-v4-pro").unwrap();
        let call = |id: &str| ToolCall {
            id: id.into(),
            name: "inspect".into(),
            arguments: json!({}),
        };
        let restored = Reply {
            source: (model.id().clone(), model.protocol()),
            model: model.id().clone(),
            reasoning_origin: None,
            text: "visible".into(),
            reasoning: "untrusted".into(),
            calls: vec![call("first"), call("next")],
            stop: Stop::ToolUse,
            usage: Usage::default(),
            cost: None,
            repairs: 0,
            images: vec![],
        };
        assert!(!restored.may_replay_reasoning(model));
        let original = restored.capture_origin(model);
        let mut replay = original.clone();
        assert!(Arc::ptr_eq(
            original.reasoning_origin.as_ref().unwrap(),
            replay.reasoning_origin.as_ref().unwrap()
        ));
        replay.calls.swap(0, 1);
        assert!(!replay.may_replay_reasoning(model));
        let mut replay = original.clone();
        replay.stop = Stop::Length;
        assert!(!replay.may_replay_reasoning(model));
        let mut replay = original.clone();
        replay.images.push(Content::Image {
            media_type: "image/png".into(),
            bytes: vec![0],
        });
        assert!(!replay.may_replay_reasoning(model));
        assert!(original.may_replay_reasoning(model));
    }
}
