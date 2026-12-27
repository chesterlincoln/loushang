//! 私有索引 v1。完整摘要覆盖作用域、顺序和终局，回放还须逐条通过领域规则。
use super::{Action, Error, Pin, Receipt, Refusal, check_request, decide, digest, sha};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub(super) const LIMIT: usize = 128;
pub(super) const MAX_INDEX: usize = 256 * 1024;
const VERSION: u8 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    version: u8,
    product: String,
    workspace: String,
    entries: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    sequence: usize,
    operation: String,
    #[serde(with = "Verb")]
    action: Action,
    expected: u64,
    source: String,
    id: String,
    release: u32,
    sha256: String,
    observed: String,
    result: Terminal,
}

// 固定 v1 存储格式，避免让公开回执或其成员承诺序列化接口。
#[derive(Serialize, Deserialize)]
#[serde(remote = "Action")]
enum Verb {
    Install,
    Update,
    Repair,
}

#[derive(Serialize, Deserialize)]
enum Terminal {
    Committed(u64),
    Refused(#[serde(with = "Reason")] Refusal),
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Refusal", deny_unknown_fields)]
enum Reason {
    Package { at: String },
    Stale,
    AlreadyInstalled,
    Missing,
    WrongSource,
    WrongRevision,
}

impl Entry {
    fn from_row(position: usize, row: &Receipt) -> Self {
        Self {
            sequence: position + 1,
            operation: row.operation.clone(),
            action: row.action,
            expected: row.expected,
            source: row.source.clone(),
            id: row.id.clone(),
            release: row.release,
            sha256: row.sha256.clone(),
            observed: row.observed.clone(),
            result: match &row.outcome {
                Ok(v) => Terminal::Committed(*v),
                Err(e) => Terminal::Refused(e.clone()),
            },
        }
    }

    fn into_row(self, product: &str, workspace: &str) -> Result<Receipt, Error> {
        let pin = Pin {
            id: self.id,
            release: self.release,
            sha256: self.sha256,
        };
        check_request(&self.operation, &self.source, &pin, 0).map_err(|_| Error::Damaged)?;
        if !sha(&self.observed) {
            return Err(Error::Damaged);
        }
        Ok(Receipt {
            product: product.into(),
            workspace: workspace.into(),
            operation: self.operation,
            action: self.action,
            expected: self.expected,
            source: self.source,
            id: pin.id,
            release: pin.release,
            sha256: pin.sha256,
            observed: self.observed,
            outcome: match self.result {
                Terminal::Committed(v) => Ok(v),
                Terminal::Refused(e) => Err(e),
            },
        })
    }
}

pub(super) fn encode(product: &str, workspace: &str, rows: &[Receipt]) -> Result<Vec<u8>, Error> {
    let index = Index {
        version: VERSION,
        product: product.into(),
        workspace: workspace.into(),
        entries: rows
            .iter()
            .enumerate()
            .map(|(i, r)| Entry::from_row(i, r))
            .collect(),
    };
    seal(&index)
}

fn seal(index: &Index) -> Result<Vec<u8>, Error> {
    let mut bytes = vec![0; 64];
    serde_json::to_writer(&mut bytes, index).map_err(|_| Error::Unavailable)?;
    if bytes.len() > MAX_INDEX {
        return Err(Error::Full);
    }
    let sum = digest(&bytes[64..]);
    bytes[..64].copy_from_slice(sum.as_bytes());
    Ok(bytes)
}

pub(super) fn decode(bytes: &[u8], product: &str, workspace: &str) -> Result<Vec<Receipt>, Error> {
    let index = parse(bytes)?;
    if index.product != product || index.workspace != workspace {
        return Err(Error::Scope);
    }
    let mut rows = Vec::new();
    let mut seen = BTreeSet::new();
    for entry in index.entries {
        if entry.sequence != rows.len() + 1 || !seen.insert(entry.operation.clone()) {
            return Err(Error::Damaged);
        }
        let row = entry.into_row(product, workspace)?;
        validate(&rows, &row)?;
        rows.push(row);
    }
    Ok(rows)
}

fn parse(bytes: &[u8]) -> Result<Index, Error> {
    let (sum, body) = bytes.split_at_checked(64).ok_or(Error::Damaged)?;
    if digest(body).as_bytes() != sum {
        return Err(Error::Damaged);
    }
    let index: Index = serde_json::from_slice(body).map_err(|_| Error::Damaged)?;
    // 固定规范编码，拒绝按位置提供的对象、别名及未识别扩展。
    if index.version != VERSION || index.entries.len() > LIMIT || seal(&index)? != bytes {
        return Err(Error::Damaged);
    }
    Ok(index)
}

fn validate(rows: &[Receipt], row: &Receipt) -> Result<(), Error> {
    // 过期先于验包。被拒原件不落盘，只回放已记录的验包拒绝和有界位置。
    let result = decide(rows, row, || {
        if let Err(Refusal::Package { at }) = &row.outcome
            && safe_position(at)
        {
            return Err(Refusal::Package { at: at.clone() });
        }
        Ok(())
    });
    if result != row.outcome {
        return Err(Error::Damaged);
    }
    if !matches!(result, Err(Refusal::Package { .. } | Refusal::Stale))
        && row.sha256 != row.observed
    {
        return Err(Error::Damaged);
    }
    Ok(())
}

fn safe_position(at: &str) -> bool {
    (1..=128).contains(&at.len())
        && at
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.[]:$".contains(&b))
}

#[cfg(test)]
mod tests;
