//! v1 每行仅一份有界记录。头和行均按规范编码回比，不接受额外内容。
use super::{
    Attempt, Binding, Book, Checkpoint, Error, Id, Input, Origin, R, ReplyAnchor, Sample, Site,
    rebuild,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};

const VERSION: u8 = 1;
const MAX_BYTES: usize = 32 << 20;
const MAX_LINE: usize = 8_000;

/// 两者均敏感。完整保存 bytes，将 seal 与工作及代次绑定后独立保管。
pub struct Frame {
    pub seal: Id,
    pub bytes: Vec<u8>,
}

#[derive(Deserialize, Serialize)]
struct Header {
    version: u8,
    accepted: Id,
}

#[derive(Deserialize, Serialize)]
struct Position {
    count: u32,
    seal: Id,
}
impl From<Checkpoint> for Position {
    fn from(p: Checkpoint) -> Self {
        Self {
            count: p.count,
            seal: p.seal,
        }
    }
}
impl From<Position> for Checkpoint {
    fn from(p: Position) -> Self {
        Self {
            count: p.count,
            seal: p.seal,
        }
    }
}

#[derive(Deserialize, Serialize)]
struct Row {
    store: String,
    session: String,
    branch: String,
    source: Id,
    site: Id,
    binding: Binding,
    begin: u64,
    round: u16,
    product_revision: String,
    reply: ReplyAnchor,
    input: Input,
    before: Position,
    confirmed: Option<Position>,
}
impl From<&Attempt> for Row {
    fn from(row: &Attempt) -> Self {
        let s = &row.sample;
        Self {
            store: s.origin.store.clone(),
            session: s.origin.session.clone(),
            branch: s.origin.branch.clone(),
            source: s.source,
            site: s.site.id(),
            binding: s.binding.clone(),
            begin: s.begin,
            round: s.round,
            product_revision: s.product_revision.clone(),
            reply: s.reply.clone(),
            input: row.input.clone(),
            before: row.before.into(),
            confirmed: row.at.map(Into::into),
        }
    }
}

impl Row {
    fn into_attempt(self) -> R<Attempt> {
        let call = &self.input.call;
        if !(1..=128).contains(&call.len())
            || call.chars().any(|c| c.is_whitespace() || c.is_control())
            || !(1..=3).contains(&self.input.number)
        {
            return Err(Error::Invalid);
        }
        let sample = Sample {
            origin: Origin {
                store: self.store,
                session: self.session,
                branch: self.branch,
            },
            source: self.source,
            site: Site::new(self.site).map_err(|_| Error::Invalid)?,
            binding: self.binding,
            begin: self.begin,
            round: self.round,
            product_revision: self.product_revision,
            reply: self.reply,
        };
        Ok(Attempt {
            sample,
            input: self.input,
            before: self.before.into(),
            at: self.confirmed.map(Into::into),
        })
    }
}

fn encode(value: &impl Serialize) -> R<Vec<u8>> {
    let bytes = serde_json::to_vec(value).map_err(|_| Error::Invalid)?;
    if bytes.len() > MAX_LINE {
        return Err(Error::Capacity);
    }
    Ok(bytes)
}
fn decode<T: DeserializeOwned + Serialize>(line: &[u8]) -> R<T> {
    if line.len() > MAX_LINE {
        return Err(Error::Capacity);
    }
    let value = serde_json::from_slice(line).map_err(|_| Error::Invalid)?;
    if encode(&value)? != line {
        return Err(Error::Invalid);
    }
    Ok(value)
}

impl Book {
    /// 生成可恢复帧，不写盘。上限 32 MiB，不能在客户端事件循环内执行。
    pub fn freeze(&self) -> R<Frame> {
        let mut bytes = encode(&Header {
            version: VERSION,
            accepted: self.accepted.digest,
        })?;
        for row in &self.rows {
            bytes.push(b'\n');
            bytes.extend_from_slice(&encode(&Row::from(row))?);
        }
        if bytes.len() > MAX_BYTES {
            return Err(Error::Capacity);
        }
        Ok(Frame {
            seal: Sha256::digest(&bytes).into(),
            bytes,
        })
    }

    /// 先限量读取，再提供第零帧与独立的最新 seal。拒绝失配、非规范和非法状态。
    /// 只支持本版往返。恢复既不核实原准备链，也不授予继续写入权。
    pub fn restore(work: &rebuild::Readback, expected: Id, bytes: &[u8]) -> R<Self> {
        let mut book = Book::new(work)?;
        let lines = verified_rows(bytes, expected, book.accepted.digest)?;
        for line in lines {
            book.register(decode::<Row>(line)?.into_attempt()?)?;
        }
        Ok(book)
    }
}

fn verified_rows(bytes: &[u8], expected: Id, accepted: Id) -> R<impl Iterator<Item = &[u8]>> {
    if bytes.len() > MAX_BYTES {
        return Err(Error::Capacity);
    }
    if <Id>::from(Sha256::digest(bytes)) != expected {
        return Err(Error::Evidence);
    }
    let mut lines = bytes.split(|&b| b == b'\n');
    let header: Header = decode(lines.next().ok_or(Error::Invalid)?)?;
    if header.version != VERSION || header.accepted != accepted {
        return Err(Error::Evidence);
    }
    Ok(lines)
}
