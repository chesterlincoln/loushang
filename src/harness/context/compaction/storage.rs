use super::{Cause, Job, Summary, validate};
use crate::harness::{Error, HistoryCheckpoint, SessionDirectory, inputs};
use serde::{Deserialize, Serialize};
const MAX_RECORD: usize = 256 * 1024;
// Opaque format. The archive is supplied by the trusted host, never the client.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    session: String,
    format: u8,
    id: String,
    scope: String,
    cause: Cause,
    history: HistoryCheckpoint,
    queue: Option<(String, u64, [u8; 32])>,
    through: u64,
    bytes: u32,
    text: String,
}

pub(super) fn encode(job: Job, text: String) -> Result<Vec<u8>, Error> {
    let saved = Saved {
        session: job.session,
        format: 1,
        id: job.id,
        scope: job.scope,
        cause: job.cause,
        history: job.history,
        queue: job.queue.map(|q| (q.identity, q.position, q.digest)),
        through: job.through,
        bytes: job.bytes,
        text,
    };
    let raw = serde_json::to_vec(&saved).map_err(|_| Error::Invalid)?;
    if raw.len() > MAX_RECORD {
        return Err(Error::Capacity);
    }
    Ok(raw)
}

/// Read only the exact original bytes retrieved from the trusted host's
/// confirmed archive. Check freshness independently. A local copy, or even
/// a structurally valid record, cannot authenticate the author or content.
pub fn reopen(
    dir: &SessionDirectory,
    id: &str,
    scope: &str,
    confirmed: &[u8],
) -> Result<Summary, Error> {
    let saved = decode(confirmed)?;
    if saved.id != id || saved.scope != scope {
        return Err(Error::Stale);
    }
    let job = Job {
        session: saved.session,
        id: saved.id,
        scope: saved.scope,
        cause: saved.cause,
        history: saved.history,
        queue: saved
            .queue
            .map(|(identity, position, digest)| inputs::Checkpoint {
                identity,
                position,
                digest,
            }),
        through: saved.through,
        bytes: saved.bytes,
    };
    let source = dir.prepare_resume(&dir.summary(&job.session)?)?;
    job.sources(&source, false)?;
    validate(&job, &saved.text)?;
    Ok(Summary {
        job,
        text: saved.text,
    })
}

fn decode(confirmed: &[u8]) -> Result<Saved, Error> {
    if confirmed.len() > MAX_RECORD {
        return Err(Error::Capacity);
    }
    if confirmed.first() != Some(&b'{') {
        return Err(Error::Corrupt);
    }
    let saved: Saved = serde_json::from_slice(confirmed).map_err(|_| Error::Corrupt)?;
    if saved.format != 1 {
        return Err(Error::Version);
    }
    if serde_json::to_vec(&saved).map_err(|_| Error::Corrupt)? != confirmed {
        return Err(Error::Corrupt);
    }
    Ok(saved)
}
