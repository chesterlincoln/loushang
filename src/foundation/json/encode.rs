use super::{Error, Kind, Limits, number};
use std::{collections::BTreeSet, io};

pub(super) fn visit(
    kind: &Kind,
    limits: Limits,
    output: Option<&mut Vec<u8>>,
) -> Result<(), Error> {
    Encoder { limits, output }.value(kind, 1)
}

struct Encoder<'a> {
    limits: Limits,
    // 构造时只核算紧凑长度，编码时由调用方持有尚未发布的缓冲区。
    output: Option<&'a mut Vec<u8>>,
}

impl Encoder<'_> {
    fn emit(&mut self, bytes: &[u8]) -> Result<(), Error> {
        self.limits.bytes = self
            .limits
            .bytes
            .checked_sub(bytes.len())
            .ok_or(Error::Bytes)?;
        if let Some(output) = &mut self.output {
            output.extend_from_slice(bytes);
        }
        Ok(())
    }

    fn string(&mut self, text: &str) -> Result<(), Error> {
        if text.len() > self.limits.bytes {
            return Err(Error::Bytes);
        }
        // UTF-8 字符串序列化只会因本地限长写入失败。转义片段直接进入 emit。
        serde_json::to_writer(self, text).map_err(|_| Error::Bytes)
    }

    fn value(&mut self, kind: &Kind, depth: usize) -> Result<(), Error> {
        self.limits.enter(depth)?;
        match kind {
            Kind::Null => self.emit(b"null"),
            Kind::Bool(b) => self.emit(if *b { b"true" } else { b"false" }),
            Kind::Number(text) => {
                number::validate(text, Error::Number)?;
                self.emit(text.as_bytes())
            }
            Kind::String(s) => self.string(s),
            Kind::Array(items) => {
                self.emit(b"[")?;
                for (index, item) in items.iter().enumerate() {
                    if index != 0 {
                        self.emit(b",")?;
                    }
                    self.value(item.kind(), depth + 1)?;
                }
                self.emit(b"]")
            }
            Kind::Object(fields) => {
                self.emit(b"{")?;
                let mut keys = BTreeSet::new();
                for (index, (key, value)) in fields.iter().enumerate() {
                    if key.len() > self.limits.bytes {
                        return Err(Error::Bytes);
                    }
                    if !keys.insert(key) {
                        return Err(Error::DuplicateKey);
                    }
                    if index != 0 {
                        self.emit(b",")?;
                    }
                    self.string(key)?;
                    self.emit(b":")?;
                    self.value(value.kind(), depth + 1)?;
                }
                self.emit(b"}")
            }
        }
    }
}

impl io::Write for Encoder<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.emit(buf).map_err(|_| io::ErrorKind::WriteZero)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaped_output_stops_within_budget_and_counting_agrees() {
        let kind = Kind::String("\0".repeat(4096));
        let mut buffer = Vec::new();
        let short = Limits {
            bytes: 4096,
            ..Limits::default()
        };
        assert_eq!(visit(&kind, short, None), Err(Error::Bytes));
        assert_eq!(visit(&kind, short, Some(&mut buffer)), Err(Error::Bytes));
        assert!(buffer.len() <= short.bytes);
        let exact = Limits {
            bytes: 6 * 4096 + 2,
            ..short
        };
        buffer.clear();
        visit(&kind, exact, None).unwrap();
        visit(&kind, exact, Some(&mut buffer)).unwrap();
        assert_eq!(buffer.len(), exact.bytes);
    }
}
