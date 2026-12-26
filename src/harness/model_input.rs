//! Private, per-attempt input snapshots for trusted recorders.
//!
//! Capture only from the same [ai::Recorder::record_attempt] callback.
//! Contents can include reasoning, credentials supplied by users in text,
//! source code and binary attachments. Never put these bytes in public logs.
pub mod archive;
mod encode;
pub mod gate;
pub mod journal;

use crate::ai::{self, Message};
use serde_json::Value;
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Unusable attempt identity or mismatched model IDs.
    Identity,
    /// Exceeded an input or output budget, or could not reserve space.
    Limit,
    /// Non-finite temperature or serialization failure.
    Invalid,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for Error {}

/// Two independent JSON documents. Neither a delivery receipt nor a grant.
pub struct Projection {
    id: String,
    number: u16,
    logical: Vec<u8>,
    prepared: Vec<u8>,
    logical_digest: [u8; 32],
    prepared_digest: [u8; 32],
}

impl std::fmt::Debug for Projection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Projection(..)")
    }
}

const BYTES: usize = 32 * 1024 * 1024;

fn json_value(v: &Value, depth: usize, budget: &mut usize) -> Result<(), Error> {
    if depth > 80 || *budget == 0 {
        return Err(Error::Limit);
    }
    *budget -= 1;
    match v {
        Value::Array(a) => {
            for s in a {
                json_value(s, depth + 1, budget)?;
            }
        }
        Value::Object(o) => {
            for s in o.values() {
                json_value(s, depth + 1, budget)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn bound(n: usize) -> Result<(), Error> {
    if n > 8192 { Err(Error::Limit) } else { Ok(()) }
}

fn validate(r: &ai::Request<'_>, body: &Value) -> Result<(), Error> {
    if r.generation.temperature.is_some_and(|t| !t.is_finite()) {
        return Err(Error::Invalid);
    }
    let mut nodes = 262_144;
    json_value(body, 1, &mut nodes)?;
    if let Some(schema) = r.schema {
        json_value(schema, 1, &mut nodes)?;
    }
    bound(r.context.tools.len())?;
    bound(r.context.messages.len())?;
    for tool in &r.context.tools {
        json_value(&tool.parameters, 1, &mut nodes)?;
    }
    for message in &r.context.messages {
        match message {
            Message::UserContent(parts) => bound(parts.len())?,
            Message::Assistant(reply) => {
                bound(reply.calls.len())?;
                bound(reply.images.len())?;
                for call in &reply.calls {
                    json_value(&call.arguments, 1, &mut nodes)?;
                }
            }
            Message::User(_) | Message::AssistantText(_) | Message::Tool { .. } => {}
        }
    }
    Ok(())
}

impl Projection {
    pub fn call_id(&self) -> &str {
        &self.id
    }

    pub fn attempt(&self) -> u16 {
        self.number
    }

    pub fn logical(&self) -> &[u8] {
        &self.logical
    }

    pub fn prepared(&self) -> &[u8] {
        &self.prepared
    }

    pub fn logical_digest(&self) -> [u8; 32] {
        self.logical_digest
    }

    pub fn prepared_digest(&self) -> [u8; 32] {
        self.prepared_digest
    }

    /// Copies the two approved views without sending or persisting either.
    /// Check route, authorization and sampling identity separately. On any
    /// error the recorder must decline the attempt.
    pub fn capture(r: ai::Request<'_>, p: ai::Prepared<'_>) -> Result<Self, Error> {
        if p.call_id.is_empty()
            || p.call_id.len() > 128
            || p.call_id
                .chars()
                .any(|c| c.is_whitespace() || c.is_control())
            || !(1..=3).contains(&p.attempt)
            || p.model != r.model.id()
        {
            return Err(Error::Identity);
        }
        validate(&r, p.body)?;
        let logical = encode::logical(&r)?;
        let prepared = encode::json(p.body)?;
        Ok(Self {
            id: p.call_id.into(),
            number: p.attempt,
            logical_digest: Sha256::digest(&logical).into(),
            prepared_digest: Sha256::digest(&prepared).into(),
            logical,
            prepared,
        })
    }
}
