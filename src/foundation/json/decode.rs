use super::{Error, Json, Kind, Limits, number};
use std::collections::BTreeSet;

pub(super) fn document(bytes: &[u8], limits: Limits) -> Result<Json, Error> {
    let mut parser = Parser {
        rest: bytes,
        limits,
    };
    let root = parser.value(1)?;
    if parser.peek().is_some() {
        return Err(Error::Syntax);
    }
    Ok(root)
}

struct Parser<'a> {
    rest: &'a [u8],
    limits: Limits,
}

impl Parser<'_> {
    fn peek(&mut self) -> Option<u8> {
        while let [b' ' | b'\r' | b'\n' | b'\t', rest @ ..] = self.rest {
            self.rest = rest;
        }
        self.rest.first().copied()
    }

    fn eat(&mut self, token: u8) -> bool {
        if self.peek() == Some(token) {
            self.rest = &self.rest[1..];
            true
        } else {
            false
        }
    }

    fn require(&mut self, token: u8) -> Result<(), Error> {
        if self.eat(token) {
            Ok(())
        } else {
            Err(Error::Syntax)
        }
    }

    fn value(&mut self, depth: usize) -> Result<Json, Error> {
        // 缺值或分隔符不构成新值。只有合法起始字节才消耗值数预算。
        let first = match self.peek() {
            Some(c @ (b'{' | b'[' | b'"' | b'n' | b't' | b'f' | b'-' | b'0'..=b'9')) => c,
            _ => return Err(Error::Syntax),
        };
        self.limits.enter(depth)?;
        self.kind(first, depth).map(Json)
    }

    fn kind(&mut self, first: u8, depth: usize) -> Result<Kind, Error> {
        match first {
            b'{' => self.object(depth),
            b'[' => self.array(depth),
            b'"' => self.string().map(Kind::String),
            b'n' => self.literal(b"null", Kind::Null),
            b't' => self.literal(b"true", Kind::Bool(true)),
            b'f' => self.literal(b"false", Kind::Bool(false)),
            // value 已排除其他起始字节，剩下的只有负号与数字。
            _ => self.number(),
        }
    }

    fn literal(&mut self, spelling: &[u8], kind: Kind) -> Result<Kind, Error> {
        self.rest = self.rest.strip_prefix(spelling).ok_or(Error::Syntax)?;
        Ok(kind)
    }

    fn string(&mut self) -> Result<String, Error> {
        if self.peek() != Some(b'"') {
            return Err(Error::Syntax);
        }
        let mut stream = serde_json::Deserializer::from_slice(self.rest).into_iter::<String>();
        let text = stream.next().and_then(Result::ok).ok_or(Error::Syntax)?;
        self.rest = &self.rest[stream.byte_offset()..];
        Ok(text)
    }

    fn number(&mut self) -> Result<Kind, Error> {
        let length = self
            .rest
            .iter()
            .take(129)
            .take_while(|b| number::token_byte(**b))
            .count();
        let (token, rest) = self.rest.split_at(length);
        let text = std::str::from_utf8(token).map_err(|_| Error::Syntax)?;
        number::validate(text, Error::Syntax)?;
        self.rest = rest;
        Ok(Kind::Number(text.to_owned()))
    }

    fn array(&mut self, depth: usize) -> Result<Kind, Error> {
        self.require(b'[')?;
        let mut items = Vec::new();
        if !self.eat(b']') {
            loop {
                items.push(self.value(depth + 1)?);
                if self.eat(b']') {
                    break;
                }
                self.require(b',')?;
            }
        }
        Ok(Kind::Array(items))
    }

    fn object(&mut self, depth: usize) -> Result<Kind, Error> {
        self.require(b'{')?;
        let mut fields = Vec::new();
        let mut keys = BTreeSet::new();
        if !self.eat(b'}') {
            loop {
                let key = self.member_name(&mut keys)?;
                fields.push((key, self.value(depth + 1)?));
                if self.eat(b'}') {
                    break;
                }
                self.require(b',')?;
            }
        }
        Ok(Kind::Object(fields))
    }

    fn member_name(&mut self, seen: &mut BTreeSet<String>) -> Result<String, Error> {
        let key = self.string()?;
        if !seen.insert(key.clone()) {
            return Err(Error::DuplicateKey);
        }
        self.require(b':')?;
        Ok(key)
    }
}
