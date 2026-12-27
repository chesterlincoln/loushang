//! Check logical history on a trusted host without retaining another transcript.
use super::{Ancestor, Binding, Entry, Error, SessionSnapshot};
use serde::de::{self, value::MapAccessDeserializer};
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};
use std::fmt;

const FORMAT: u8 = 1;
const MANAGED: u8 = super::continuation::FORMAT as u8;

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

    pub(super) fn capture(
        binding: &Binding,
        ancestry: &[Ancestor],
        entries: &[Entry],
        first: Option<u64>,
    ) -> Result<Self, Error> {
        // The v1 tuple and compact JSON representation are fixed. Stream the
        // borrowed prefix for both readers and writers without a second log.
        let mut digest = Sha256::new();
        let first = first.filter(|n| *n <= entries.len() as u64);
        let format = if super::continuation::managed(ancestry, first) {
            serde_json::to_writer(
                &mut digest,
                &("loushang.history.v9", binding, ancestry, entries, first),
            )
            .map_err(|_| Error::Io)?;
            MANAGED
        } else {
            serde_json::to_writer(
                &mut digest,
                &("loushang.history.v1", binding, ancestry, entries),
            )
            .map_err(|_| Error::Io)?;
            FORMAT
        };
        Ok(Self(Record {
            format,
            through: entries.len() as u64,
            digest: digest.finalize().into(),
        }))
    }
}

// A derived struct alone also accepts positional arrays. Require a map and
// pass its members straight through so serde can still detect duplicates.
pub(super) fn object<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    decoder: D,
) -> Result<T, D::Error> {
    struct Object<T>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>> de::Visitor<'de> for Object<T> {
        type Value = T;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a versioned history object")
        }
        fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
            T::deserialize(MapAccessDeserializer::new(map))
        }
    }
    decoder.deserialize_map(Object(std::marker::PhantomData))
}

impl<'de> Deserialize<'de> for HistoryCheckpoint {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        let record: Record = object(decoder)?;
        if !matches!(record.format, FORMAT | MANAGED) {
            return Err(de::Error::custom("unsupported history checkpoint"));
        }
        Ok(Self(record))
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
        HistoryCheckpoint::capture(self.binding(), self.ancestry(), entries, self.managed_from)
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
