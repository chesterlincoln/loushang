//! Serialize borrowed, explicitly selected fields directly to a bounded sink.
use super::{BYTES, Error};
use crate::ai::{self, Content, Message};
use base64::{display::Base64Display, engine::general_purpose::STANDARD};
use serde::{Serialize, Serializer};
use serde_json::Value;
use std::{fmt, io};

#[derive(Default)]
struct Buffer(Vec<u8>);

impl io::Write for Buffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let bytes_left = BYTES - self.0.len();
        if bytes.len() > bytes_left {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        // Grow geometrically, without requesting a capacity above BYTES.
        let required = self.0.len() + bytes.len();
        if required > self.0.capacity() {
            let size = required.max(1024).next_power_of_two();
            self.0
                .try_reserve_exact(size - self.0.len())
                .map_err(|_| io::ErrorKind::OutOfMemory)?;
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(super) fn json(value: &impl Serialize) -> Result<Vec<u8>, Error> {
    let mut buffer = Buffer::default();
    serde_json::to_writer(&mut buffer, value).map_err(|error| {
        if error.is_io() {
            Error::Limit
        } else {
            Error::Invalid
        }
    })?;
    Ok(buffer.0)
}

struct DisplayValue<T>(T);

impl<T: fmt::Display> Serialize for DisplayValue<T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(&self.0)
    }
}

// Convert only the item currently being written, including nested lists.
struct List<'a, T, V>(&'a [T], fn(&'a T) -> V);

impl<T, V: Serialize> Serialize for List<'_, T, V> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(self.0.iter().map(self.1))
    }
}

struct Data<'a>(&'a [u8]);

impl Serialize for Data<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        // Both Base64Display and serde_json's collect_str stream in chunks.
        s.collect_str(&Base64Display::new(self.0, &STANDARD))
    }
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Part<'a> {
    Text { text: &'a str },
    Image { media_type: &'a str, data: Data<'a> },
    Attachment { media_type: &'a str, data: Data<'a> },
}

fn part(c: &Content) -> Part<'_> {
    match c {
        Content::Text(text) => Part::Text { text },
        Content::Image { media_type, bytes } => Part::Image {
            media_type,
            data: Data(bytes),
        },
        Content::Attachment { media_type, bytes } => Part::Attachment {
            media_type,
            data: Data(bytes),
        },
    }
}

#[derive(Serialize)]
struct Call<'a> {
    id: &'a str,
    name: &'a str,
    arguments: &'a Value,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Entry<'a> {
    User {
        text: &'a str,
    },
    AssistantText {
        text: &'a str,
    },
    UserContent {
        content: List<'a, Content, Part<'a>>,
    },
    Tool {
        id: &'a str,
        content: &'a str,
        failed: bool,
    },
    Assistant {
        text: &'a str,
        reasoning: &'a str,
        calls: List<'a, ai::ToolCall, Call<'a>>,
        images: List<'a, Content, Part<'a>>,
        stop: &'static str,
    },
}

fn entry(message: &Message) -> Entry<'_> {
    match message {
        Message::User(text) => Entry::User { text },
        Message::AssistantText(text) => Entry::AssistantText { text },
        Message::UserContent(content) => Entry::UserContent {
            content: List(content, part),
        },
        Message::Tool {
            id,
            content,
            failed,
        } => Entry::Tool {
            id,
            content,
            failed: *failed,
        },
        Message::Assistant(reply) => Entry::Assistant {
            text: &reply.text,
            reasoning: &reply.reasoning,
            calls: List(&reply.calls, |c| Call {
                id: &c.id,
                name: &c.name,
                arguments: &c.arguments,
            }),
            images: List(&reply.images, part),
            stop: match reply.stop {
                ai::Stop::Complete => "complete",
                ai::Stop::Length => "length",
                ai::Stop::ToolUse => "tool_use",
            },
        },
    }
}

#[derive(Serialize)]
struct Target<'a> {
    id: DisplayValue<&'a ai::ModelId>,
    protocol: DisplayValue<ai::Protocol>,
    base_url: &'a str,
    upstream_id: &'a str,
    region: Option<&'a str>,
    lane: Option<&'a str>,
}

#[derive(Serialize)]
struct Tool<'a> {
    name: &'a str,
    description: &'a str,
    parameters: &'a Value,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Reasoning<'a> {
    Default,
    Disabled,
    Enabled,
    Effort(&'a str),
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Choice<'a> {
    Auto,
    None,
    Required,
    Named(&'a str),
}

#[derive(Serialize)]
struct Options<'a> {
    streaming: bool,
    schema: Option<&'a Value>,
    max_output_tokens: Option<u64>,
    temperature: Option<f64>,
    reasoning: Reasoning<'a>,
    tool_choice: Choice<'a>,
    cache_key: Option<&'a str>,
    cache_retention: Option<&'static str>,
}

#[derive(Serialize)]
struct Document<'a> {
    version: u8,
    model: Target<'a>,
    system: Option<&'a str>,
    messages: List<'a, Message, Entry<'a>>,
    tools: List<'a, ai::Tool, Tool<'a>>,
    options: Options<'a>,
}

pub(super) fn logical(r: &ai::Request<'_>) -> Result<Vec<u8>, Error> {
    let m = r.model;
    let g = r.generation;
    json(&Document {
        version: 1,
        model: Target {
            id: DisplayValue(m.id()),
            protocol: DisplayValue(m.protocol()),
            base_url: m.base_url(),
            upstream_id: m.upstream_id(),
            region: m.region(),
            lane: m.lane(),
        },
        system: r.context.system.as_deref(),
        messages: List(&r.context.messages, entry),
        tools: List(&r.context.tools, |t| Tool {
            name: &t.name,
            description: &t.description,
            parameters: &t.parameters,
        }),
        options: Options {
            streaming: r.streaming,
            schema: r.schema,
            max_output_tokens: g.max_output_tokens,
            temperature: g.temperature,
            reasoning: match &g.reasoning {
                ai::Reasoning::Default => Reasoning::Default,
                ai::Reasoning::Disabled => Reasoning::Disabled,
                ai::Reasoning::Enabled => Reasoning::Enabled,
                ai::Reasoning::Effort(e) => Reasoning::Effort(e),
            },
            tool_choice: match &g.tool_choice {
                ai::ToolChoice::Auto => Choice::Auto,
                ai::ToolChoice::None => Choice::None,
                ai::ToolChoice::Required => Choice::Required,
                ai::ToolChoice::Named(n) => Choice::Named(n),
            },
            cache_key: g.cache_key.as_deref(),
            cache_retention: g.cache_retention.map(|c| match c {
                ai::CacheRetention::Short => "short",
                ai::CacheRetention::Long => "long",
            }),
        },
    })
}

impl super::Projection {
    /// Reuse the same limits as capture, reserving a single JSON node for
    /// the absent prepared body. Only the byte count leaves this module.
    pub(in crate::harness) fn logical_len(r: &ai::Request<'_>) -> Option<u64> {
        super::validate(r, &Value::Null).ok()?;
        u64::try_from(logical(r).ok()?.len()).ok()
    }
}
