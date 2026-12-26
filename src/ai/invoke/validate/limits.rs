//! Bound caller-supplied JSON before schema compilation or pairing. This is
//! not an execution sandbox for untrusted schemas.
use super::*;
use CallError::Limit;
use std::io::{self, Write};

const MAX_JSON_BYTES: usize = 256 * 1024;
const MAX_DEPTH: usize = 64;

struct Metadata {
    bytes: usize,
    items: usize,
}

impl Metadata {
    fn text(&mut self, value: &str) -> Result<(), CallError> {
        self.bytes = self.bytes.checked_sub(value.len()).ok_or(Limit)?;
        Ok(())
    }

    fn item(&mut self) -> Result<(), CallError> {
        self.items = self.items.checked_sub(1).ok_or(Limit)?;
        Ok(())
    }

    fn inspect(&mut self, value: &Value, remaining: usize) -> Result<(), CallError> {
        let depth = remaining.checked_sub(1).ok_or(Limit)?;
        self.item()?;
        match value {
            Value::String(s) => self.text(s)?,
            Value::Array(values) => {
                for v in values {
                    self.inspect(v, depth)?;
                }
            }
            Value::Object(fields) => {
                for (key, v) in fields {
                    self.text(key)?;
                    self.inspect(v, depth)?;
                }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
        Ok(())
    }

    fn document(&mut self, value: &Value) -> Result<(), CallError> {
        self.inspect(value, MAX_DEPTH)?;
        // Only traverse a depth-bounded tree. Count escapes and punctuation
        // without ever constructing an encoded copy.
        serde_json::to_writer(ByteLimit(MAX_JSON_BYTES), value).map_err(|_| Limit)
    }
}

struct ByteLimit(usize);

impl Write for ByteLimit {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0 = self
            .0
            .checked_sub(buf.len())
            .ok_or(io::ErrorKind::FileTooLarge)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(super) fn metadata(ctx: &Context, schema: Option<&Value>) -> Result<(), CallError> {
    let mut budget = Metadata {
        bytes: 16 * 1024 * 1024,
        items: 65536,
    };
    for tool in &ctx.tools {
        budget.text(&tool.name)?;
        budget.text(&tool.description)?;
        budget.document(&tool.parameters)?;
    }
    if let Some(value) = schema {
        budget.document(value)?;
    }
    for message in &ctx.messages {
        match message {
            Message::Tool { id, .. } => budget.text(id)?,
            Message::Assistant(reply) => {
                for call in &reply.calls {
                    budget.item()?;
                    budget.text(&call.id)?;
                    budget.text(&call.name)?;
                    budget.document(&call.arguments)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_encoding_counts_escapes_without_consuming_overrun() {
        let value = Value::String("字\n\"\\".into());
        let size = serde_json::to_vec(&value).unwrap().len();
        let mut exact = ByteLimit(size);
        serde_json::to_writer(&mut exact, &value).unwrap();
        assert_eq!(exact.0, 0);
        let mut short = ByteLimit(size - 1);
        assert!(serde_json::to_writer(&mut short, &value).is_err());
        let mut byte = ByteLimit(1);
        assert!(byte.write_all(b"too long").is_err());
        assert_eq!(byte.0, 1);
    }
}
