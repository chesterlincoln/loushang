//! Decode object members before duplicate names can be lost. Keep numeric
//! tokens and objects distinct even with serde_json/arbitrary_precision.
use super::CallError;
use serde_json::{Map, Value};

pub(super) struct Budget {
    remaining: usize,
    depth: usize,
}

impl Budget {
    pub(super) fn payload() -> Self {
        Self {
            remaining: 65536,
            depth: 64,
        }
    }

    pub(super) fn parse(&mut self, bytes: &[u8], invalid: CallError) -> Result<Value, CallError> {
        let mut parser = Parser {
            bytes,
            remaining: &mut self.remaining,
            invalid,
        };
        let value = parser.value(self.depth)?;
        if parser.peek().is_some() {
            return Err(parser.invalid);
        }
        Ok(value)
    }
}

pub(super) fn envelope(bytes: &[u8]) -> Result<Value, CallError> {
    Budget {
        remaining: 131072,
        depth: 96,
    }
    .parse(bytes, CallError::Protocol)
}

struct Parser<'a> {
    bytes: &'a [u8],
    remaining: &'a mut usize,
    invalid: CallError,
}

impl Parser<'_> {
    fn peek(&mut self) -> Option<u8> {
        while let [b' ' | b'\t' | b'\n' | b'\r', rest @ ..] = self.bytes {
            self.bytes = rest;
        }
        self.bytes.first().copied()
    }

    fn eat(&mut self, byte: u8) -> bool {
        if self.peek() != Some(byte) {
            return false;
        }
        self.bytes = &self.bytes[1..];
        true
    }

    fn require(&mut self, byte: u8) -> Result<(), CallError> {
        if self.eat(byte) {
            Ok(())
        } else {
            Err(self.invalid.clone())
        }
    }

    fn scalar<T: serde::de::DeserializeOwned>(&mut self) -> Result<T, CallError> {
        let mut stream = serde_json::Deserializer::from_slice(self.bytes).into_iter::<T>();
        let value = stream
            .next()
            .and_then(Result::ok)
            .ok_or_else(|| self.invalid.clone())?;
        self.bytes = &self.bytes[stream.byte_offset()..];
        Ok(value)
    }

    fn value(&mut self, depth: usize) -> Result<Value, CallError> {
        // A separator or EOF cannot start a value and costs no budget.
        // Once a new value starts, enforce limits before decoding it.
        if !matches!(
            self.peek(),
            Some(b'{' | b'[' | b'"' | b'-' | b'0'..=b'9' | b't' | b'f' | b'n')
        ) {
            return Err(self.invalid.clone());
        }
        let next = depth.checked_sub(1).ok_or(CallError::Limit)?;
        *self.remaining = self.remaining.checked_sub(1).ok_or(CallError::Limit)?;
        if self.eat(b'{') {
            let mut fields = Map::new();
            if !self.eat(b'}') {
                loop {
                    if self.peek() != Some(b'"') {
                        return Err(self.invalid.clone());
                    }
                    let key: String = self.scalar()?;
                    if fields.contains_key(&key) {
                        return Err(self.invalid.clone());
                    }
                    self.require(b':')?;
                    fields.insert(key, self.value(next)?);
                    if self.eat(b'}') {
                        break;
                    }
                    self.require(b',')?;
                }
            }
            Ok(Value::Object(fields))
        } else if self.eat(b'[') {
            let mut values = Vec::new();
            if !self.eat(b']') {
                loop {
                    values.push(self.value(next)?);
                    if self.eat(b']') {
                        break;
                    }
                    self.require(b',')?;
                }
            }
            Ok(Value::Array(values))
        } else {
            self.scalar()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn nested(n: usize) -> String {
        format!("{}0{}", "[".repeat(n - 1), "]".repeat(n - 1))
    }
    fn wide(n: usize) -> String {
        format!("[{}0]", "0,".repeat(n - 2))
    }
    #[test]
    fn bounds_include_the_root() {
        let payload = |s: String| Budget::payload().parse(s.as_bytes(), CallError::InvalidOutput);
        for (n, make) in [(64, nested as fn(usize) -> String), (65536, wide)] {
            assert!(payload(make(n)).is_ok());
            assert_eq!(payload(make(n + 1)), Err(CallError::Limit));
        }
        for (n, make) in [(96, nested as fn(usize) -> String), (131072, wide)] {
            assert!(envelope(make(n).as_bytes()).is_ok());
            assert_eq!(envelope(make(n + 1).as_bytes()), Err(CallError::Limit));
        }
    }
    #[test]
    fn tools_share_the_same_budget() {
        let mut budget = Budget::payload();
        for _ in 0..2 {
            budget
                .parse(wide(32768).as_bytes(), CallError::Protocol)
                .unwrap();
        }
        assert_eq!(
            budget.parse(b"{}", CallError::Protocol),
            Err(CallError::Limit)
        );
    }
}

#[cfg(test)]
mod syntax {
    use super::*;
    #[test]
    fn rejects_bad_separators_and_incomplete_inputs() {
        for bad in [
            "",
            " ",
            "{",
            "[",
            "]",
            "}",
            ",",
            "[0,]",
            "[1 2]",
            "[{},]",
            "[1{}]",
            "[2,,3]",
            "[truefalse]",
            r#"{"x":1,}"#,
            r#"{"x":2 "y":3}"#,
            r#"{x:1}"#,
            r#"{"x" 1}"#,
            r#"{"x":}"#,
            "0 0",
            "null{}",
            "[]{}",
            "-",
            "00",
            "1e",
            "1.",
            "true\u{b}",
            "[null\u{c}]",
            r#""\ud800""#,
            r#"["bad\q"]"#,
        ] {
            assert_eq!(envelope(bad.as_bytes()), Err(CallError::Protocol), "{bad}");
        }
        assert_eq!(envelope(b"\"\xff\""), Err(CallError::Protocol));
    }
    #[test]
    fn valid_tokens_and_whitespace_match_serde() {
        for text in [
            "{}",
            "[]",
            " \t[\r{\n \"a\" : 1 \t, \"abc\" : [] } ,true, null] ",
            r#"{"\ud83d\ude00":"字","a/b":"x\\y\"z","é":false,"e\u0301":true}"#,
            "[0,-1.2e-5,18446744073709551615,-9223372036854775808]",
        ] {
            assert_eq!(
                envelope(text.as_bytes()).unwrap(),
                serde_json::from_str::<Value>(text).unwrap()
            );
        }
    }
}

#[cfg(test)]
mod boundary {
    use super::*;
    #[test]
    fn missing_value_at_limit_is_still_syntax_error() {
        for invalid in [CallError::Protocol, CallError::InvalidOutput] {
            let read = |s: &str| Budget::payload().parse(s.as_bytes(), invalid.clone());
            let prefix = format!(r#"{{"x":[{}"#, "0,".repeat(65534));
            for tail in ["]}", "", " \r\n", ",", "!"] {
                assert_eq!(read(&format!("{prefix}{tail}")), Err(invalid.clone()));
            }
            assert_eq!(read(&format!("{prefix} 0]}}")), Err(CallError::Limit));
            for tail in ["-", "tru"] {
                assert_eq!(read(&format!("{prefix}{tail}")), Err(CallError::Limit));
            }
            // Root + array + 65,534 values. Duplicate is detected before
            // a missing or excess value could be parsed.
            for tail in ["", "0}"] {
                let repeated = format!(r#"{{"x":[{}0],"x":{tail}"#, "0,".repeat(65533));
                assert_eq!(read(&repeated), Err(invalid.clone()));
            }
            let last = "[".repeat(64);
            assert_eq!(read(&last), Err(invalid.clone()));
            assert_eq!(read(&format!("{last}0")), Err(CallError::Limit));
        }
        let prefix = format!(r#"{{"x":[{}"#, "0,".repeat(131070));
        assert_eq!(
            envelope(format!("{prefix}]}}").as_bytes()),
            Err(CallError::Protocol)
        );
        assert_eq!(
            envelope(format!("{prefix}0]}}").as_bytes()),
            Err(CallError::Limit)
        );
    }
}
