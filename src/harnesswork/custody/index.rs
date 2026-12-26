//! 只保管确认信息。头绑定原账本、工作、两根及文件，不存事件副本。
use super::*;
use serde::{Deserialize, Serialize};
pub(super) const MAX_INDEX: usize = 1024 + 80 * rebuild::MAX_EVENTS;
const FORMAT: &[u8] = b"WC1\n";

#[derive(Serialize, Deserialize, PartialEq)]
struct Header([u8; 16], String, String, String, [(u64, u64); 4]);
fn header(key: &Key, pair: &Pair) -> Result<Header, Error> {
    let w = &key.work;
    Ok(Header(
        key.ledger,
        w.scope.product.clone(),
        w.scope.workspace.clone(),
        w.id.clone(),
        pair.binding()?,
    ))
}
pub(super) fn init(key: &Key, pair: &mut Pair) -> Result<Hash, Error> {
    let mut bytes = FORMAT.to_vec();
    serde_json::to_writer(&mut bytes, &header(key, pair)?).map_err(|_| Error::Invalid)?;
    bytes.push(b'\n');
    let hash: Hash = Sha256::digest(&bytes).into();
    bytes.extend(hash);
    pair.init(&bytes)?;
    Ok(hash)
}
pub(super) fn entry(previous: Hash, seq: u64, len: u64, digest: Hash) -> ([u8; 80], Hash) {
    let mut row = [0u8; 80];
    row[..8].copy_from_slice(&seq.to_le_bytes());
    row[8..16].copy_from_slice(&len.to_le_bytes());
    row[16..48].copy_from_slice(&digest);
    let hash: Hash = Sha256::new()
        .chain_update(previous)
        .chain_update(&row[..48])
        .finalize()
        .into();
    row[48..].copy_from_slice(&hash);
    (row, hash)
}
// 只在保管层内部流转。完整确认链和全部分组合法后才可消费重放结果。
pub(super) struct Checked {
    pub book: Ledger,
    pub mark: Mark,
    pub chain: Hash,
    pub stream: Sha256,
    pub len: usize,
}
pub(super) fn latest(pair: &Pair, key: &Key, floor: Option<&Mark>) -> Result<Checked, Error> {
    let (data, control) = pair.read()?;
    if control.len() < FORMAT.len() {
        return Err(Error::Incomplete);
    }
    if !control.starts_with(FORMAT) {
        return Err(Error::Unsupported);
    }
    let end = control[FORMAT.len()..]
        .iter()
        .position(|x| *x == b'\n')
        .ok_or(Error::Incomplete)?
        + FORMAT.len()
        + 1;
    if end + 32 > 1024 {
        return Err(Error::Capacity);
    }
    let mut chain: Hash = Sha256::digest(&control[..end]).into();
    if control.get(end..end + 32).ok_or(Error::Incomplete)? != chain {
        return Err(Error::Corrupt);
    }
    let raw = &control[FORMAT.len()..end - 1];
    let parsed: Header = serde_json::from_slice(raw).map_err(|_| Error::Corrupt)?;
    if serde_json::to_vec(&parsed).map_err(|_| Error::Corrupt)? != raw {
        return Err(Error::Corrupt);
    }
    if parsed != header(key, pair)? {
        return Err(Error::Foreign);
    }
    let mut stream = Sha256::new();
    let mut offset = 0;
    let mut cuts = Vec::new();
    let mut found = floor.is_none();
    let records = &control[end + 32..];
    if !records.len().is_multiple_of(80) {
        return Err(Error::Incomplete);
    }
    if records.len() / 80 > rebuild::MAX_EVENTS {
        return Err(Error::Capacity);
    }
    cuts.reserve_exact(records.len() / 80);
    for raw in records.as_chunks::<80>().0 {
        let seq = u64::from_le_bytes(raw[..8].try_into().map_err(|_| Error::Corrupt)?);
        let len = u64::from_le_bytes(raw[8..16].try_into().map_err(|_| Error::Corrupt)?);
        let digest = raw[16..48].try_into().map_err(|_| Error::Corrupt)?;
        let (expected, next) = entry(chain, seq, len, digest);
        if &expected != raw {
            return Err(Error::Corrupt);
        }
        if seq >= rebuild::MAX_EVENTS as u64 || len > rebuild::MAX_BYTES as u64 {
            return Err(Error::Capacity);
        }
        let len = len as usize;
        if len <= offset {
            return Err(Error::Corrupt);
        }
        let part = data.get(offset..len).ok_or(Error::Incomplete)?;
        let start = cuts.last().map_or(0, |s: &u64| s + 1);
        if !part.ends_with(b"\n")
            || seq < start
            || part.iter().filter(|x| **x == b'\n').count() as u64
                != seq - start + 1 + if start == 0 { 2 } else { 0 }
        {
            return Err(Error::Corrupt);
        }
        stream.update(part);
        if <Hash>::from(stream.clone().finalize()) != digest {
            return Err(Error::Corrupt);
        }
        if let Some(min) = floor
            && seq == min.sequence
            && min.digest == digest
        {
            found = true;
        }
        cuts.push(seq);
        offset = len;
        chain = next;
    }
    if data.len() != offset {
        return Err(Error::Incomplete);
    }
    let seq = cuts.last().copied().ok_or(Error::Empty)?;
    if let Some(min) = floor
        && min.sequence > seq
    {
        return Err(Error::Behind);
    }
    if !found {
        return Err(Error::Conflict);
    }
    let mark = Mark {
        ledger: key.ledger,
        work: key.work.clone(),
        sequence: seq,
        digest: stream.clone().finalize().into(),
    };
    // 上面已逐段核实字节、长度与累计摘要；解码只执行一次，不再复制整帧。
    let book = rebuild::replay_book(&mark, &data).map_err(Error::History)?;
    let history = book.history(&key.work).map_err(|_| Error::Corrupt)?;
    let mut start = 0;
    for cut in cuts {
        let segment = history.get(start..=cut as usize).ok_or(Error::Corrupt)?;
        if !legal(start, segment) {
            return Err(Error::Corrupt);
        }
        start = cut as usize + 1;
    }
    Ok(Checked {
        book,
        mark,
        chain,
        stream,
        len: offset,
    })
}
