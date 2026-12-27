//! Check logical history on a trusted host without retaining another transcript.
use super::{Entry, Error, SessionSnapshot};
use serde::de::{self, value::MapAccessDeserializer};
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};
use std::fmt;

const FORMAT: u8 = 1;

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Record {
    format: u8,
    through: u64,
    digest: [u8; 32],
}

/// Evidence for a verified prefix of one session, including its copied ancestry.
///
/// Keep the serialized value in independent, trusted storage bound to the
/// original source, account, workspace and control generation. The digest
/// is sensitive and does not authenticate its holder. It cannot distinguish
/// identical copies or simultaneous rollback of the history and evidence.
///
/// Store the entire value as JSON. Apply a size limit before deserializing
/// directly from the original bytes so duplicate members can be rejected.
/// Stop on missing, malformed or unsupported evidence. Never reconstruct an
/// expected checkpoint from the current history or fall back to a count.
#[derive(Serialize, Clone, PartialEq, Eq)]
#[serde(transparent)]
pub struct HistoryCheckpoint(Record);

impl HistoryCheckpoint {
    /// Count of local entries covered. Copied ancestors are always included.
    pub fn revision(&self) -> u64 {
        self.0.through
    }
}

impl<'de> Deserialize<'de> for HistoryCheckpoint {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        // A derived struct alone also accepts positional arrays.
        struct Object;
        impl<'de> de::Visitor<'de> for Object {
            type Value = HistoryCheckpoint;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a versioned history checkpoint object")
            }
            fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                let record = Record::deserialize(MapAccessDeserializer::new(map))?;
                if record.format != FORMAT {
                    return Err(de::Error::custom("unsupported history checkpoint"));
                }
                Ok(HistoryCheckpoint(record))
            }
        }
        decoder.deserialize_map(Object)
    }
}

impl SessionSnapshot {
    /// Capture the first `through` local entries after verifying them independently.
    ///
    /// Zero still covers the binding and all copied ancestor segments.
    /// Returns [Error::Invalid] past the end and [Error::Io] on encoding failure.
    /// Reading a visible record does not prove durability or external delivery.
    /// Work is linear in the encoded prefix and ancestors. Run off the UI thread.
    pub fn history_checkpoint(&self, through: u64) -> Result<HistoryCheckpoint, Error> {
        let count = usize::try_from(through).map_err(|_| Error::Invalid)?;
        let entries = self.entries.get(..count).ok_or(Error::Invalid)?;
        // v1 fixes the tuple, fields and compact JSON representation. Stream
        // borrowed values directly so even a full session needs no second buffer.
        let prefix = (
            "loushang.history.v1",
            self.binding(),
            self.ancestry(),
            entries,
        );
        let mut digest = Sha256::new();
        serde_json::to_writer(&mut digest, &prefix).map_err(|_| Error::Io)?;
        Ok(HistoryCheckpoint(Record {
            format: FORMAT,
            through,
            digest: digest.finalize().into(),
        }))
    }

    /// Return unverified local entries after the trusted prefix on this snapshot.
    ///
    /// A shorter history, different binding, changed ancestry or changed prefix
    /// returns [Error::Stale]. Encoding failures return [Error::Io]. Check each
    /// new entry before advancing. Recheck the queue, source and current authority
    /// separately, even for an empty suffix. A new selection requires new checks.
    /// Cost is the same as [Self::history_checkpoint] for the known position.
    pub fn since_checkpoint(&self, known: &HistoryCheckpoint) -> Result<&[Entry], Error> {
        if known.revision() > self.revision()
            || self.history_checkpoint(known.revision())? != *known
        {
            return Err(Error::Stale);
        }
        self.since(known.revision())
    }
}

#[cfg(test)]
mod tests;
