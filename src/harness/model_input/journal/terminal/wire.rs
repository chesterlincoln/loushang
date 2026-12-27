//! Private LSIT v1. Little-endian integers, byte lengths and counts.
//! Table indices are stable wire tags, independent of SDK discriminants.
use super::{Checkpoint, Error, Id, LIMIT, R, Record};
use crate::ai::{CallError, Outcome, Stop, Transport, Usage};

const MAGIC: &[u8; 5] = b"LSIT\x01";
const RESULTS: [Result<Stop, CallError>; 16] = [
    Ok(Stop::Complete),
    Ok(Stop::Length),
    Ok(Stop::ToolUse),
    Err(CallError::InvalidInput),
    Err(CallError::Unsupported),
    Err(CallError::Authentication),
    Err(CallError::Unavailable),
    Err(CallError::OutcomeUnknown),
    Err(CallError::Timeout),
    Err(CallError::IdleTimeout),
    Err(CallError::Cancelled),
    Err(CallError::Protocol),
    Err(CallError::InvalidOutput),
    Err(CallError::Truncated),
    Err(CallError::Recording),
    Err(CallError::Limit),
];

// A u16 denotes either a tag below 100 or the original HTTP status.
const FACTS: [Transport; 5] = [
    Transport::Unknown,
    Transport::LocalFailure,
    Transport::ConnectFailed,
    Transport::Response,
    Transport::Conflict,
];

fn tag<T: PartialEq>(table: &[T], value: &T) -> R<u8> {
    table
        .iter()
        .position(|v| v == value)
        .and_then(|index| u8::try_from(index).ok())
        .ok_or(Error::Conflict)
}

impl Record {
    pub(in super::super) fn encode(&self) -> R<Vec<u8>> {
        let mut bytes = MAGIC.to_vec();
        bytes.extend(self.site);
        bytes.push(self.call.len() as u8);
        bytes.extend(self.call.as_bytes());
        bytes.push(self.refs.len() as u8);
        for at in &self.refs {
            bytes.extend(at.count.to_le_bytes());
            bytes.extend(at.seal);
        }
        self.write_observations(&mut bytes)?;
        self.write_usage(&mut bytes);
        if bytes.len() > LIMIT {
            return Err(Error::Conflict);
        }
        Ok(bytes)
    }

    fn write_observations(&self, bytes: &mut Vec<u8>) -> R<()> {
        bytes.push(tag(&RESULTS, &self.result)?);
        bytes.push(self.attempts.len() as u8);
        for fact in &self.attempts {
            let code = match fact {
                Transport::HttpStatus(status) => *status,
                _ => u16::from(tag(&FACTS, fact)?),
            };
            bytes.extend(code.to_le_bytes());
        }
        Ok(())
    }

    fn write_usage(&self, bytes: &mut Vec<u8>) {
        let Usage {
            input,
            output,
            reasoning,
            cache_read,
            cache_write,
            total,
        } = self.usage;
        for value in [input, output, reasoning, cache_read, cache_write, total] {
            bytes.push(u8::from(value.is_some()));
            if let Some(n) = value {
                bytes.extend(n.to_le_bytes());
            }
        }
    }

    pub(in super::super) fn decode(bytes: &[u8]) -> R<Self> {
        let (site, call_id, mut rest) = header(bytes)?;
        let refs = references(&mut rest)?;
        let (result, attempts) = observations(&mut rest)?;
        let usage = read_usage(&mut rest)?;
        if !rest.is_empty() {
            return Err(Error::Corrupt);
        }
        let out = Outcome {
            call_id,
            attempts: attempts.len() as u16,
            result,
            usage: &usage,
        };
        Self::new(site, refs, out, &attempts).map_err(|_| Error::Corrupt)
    }
}

fn header(bytes: &[u8]) -> R<(Id, &str, &[u8])> {
    if bytes.len() > LIMIT {
        return Err(Error::Corrupt);
    }
    let mut data = bytes.strip_prefix(MAGIC).ok_or(Error::Corrupt)?;
    let site = take(&mut data)?;
    let len = byte(&mut data)?;
    let (name, rest) = data.split_at_checked(len).ok_or(Error::Corrupt)?;
    let call_id = std::str::from_utf8(name).map_err(|_| Error::Corrupt)?;
    Ok((site, call_id, rest))
}

fn references(bytes: &mut &[u8]) -> R<Vec<Checkpoint>> {
    (0..count(bytes)?)
        .map(|_| {
            Ok(Checkpoint {
                count: u32::from_le_bytes(take(bytes)?),
                seal: take(bytes)?,
            })
        })
        .collect()
}

fn observations(bytes: &mut &[u8]) -> R<(Result<Stop, CallError>, Vec<Transport>)> {
    let result = RESULTS.get(byte(bytes)?).ok_or(Error::Corrupt)?.clone();
    let attempts = (0..count(bytes)?)
        .map(|_| fact(bytes))
        .collect::<R<Vec<_>>>()?;
    Ok((result, attempts))
}

fn read_usage(bytes: &mut &[u8]) -> R<Usage> {
    Ok(Usage {
        input: counter(bytes)?,
        output: counter(bytes)?,
        reasoning: counter(bytes)?,
        cache_read: counter(bytes)?,
        cache_write: counter(bytes)?,
        total: counter(bytes)?,
    })
}

fn take<const N: usize>(bytes: &mut &[u8]) -> R<[u8; N]> {
    let (value, rest) = bytes.split_first_chunk().ok_or(Error::Corrupt)?;
    *bytes = rest;
    Ok(*value)
}

fn byte(bytes: &mut &[u8]) -> R<usize> {
    Ok(usize::from(take::<1>(bytes)?[0]))
}

fn count(bytes: &mut &[u8]) -> R<usize> {
    match byte(bytes)? {
        n @ 1..=3 => Ok(n),
        _ => Err(Error::Corrupt),
    }
}

fn fact(bytes: &mut &[u8]) -> R<Transport> {
    match u16::from_le_bytes(take(bytes)?) {
        code @ 100..=999 => Ok(Transport::HttpStatus(code)),
        tag => FACTS.get(usize::from(tag)).copied().ok_or(Error::Corrupt),
    }
}

fn counter(bytes: &mut &[u8]) -> R<Option<u64>> {
    match byte(bytes)? {
        0 => Ok(None),
        1 => Ok(Some(u64::from_le_bytes(take(bytes)?))),
        _ => Err(Error::Corrupt),
    }
}
