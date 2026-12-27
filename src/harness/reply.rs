//! Correlate a recorded sample with its local projection, even if publication failed.
use super::{Action, Entry, Error, HistoryCheckpoint, Session, SessionSnapshot, progress};
use serde::{Deserialize, Deserializer, Serialize, de};
use uuid::{Uuid, Variant};

const FORMAT: u8 = 1;

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Record {
    format: u8,
    prefix: HistoryCheckpoint,
    operation: String,
}

/// A trusted writer's lookup key for one logical sample, shared by its attempts.
///
/// Save the whole JSON value in independent, protected storage with the original
/// request, source, authority, call and attempt evidence before allowing send.
/// Limit the input size and deserialize directly from the original bytes.
/// Missing, unreadable or rolled-back evidence must stop reconciliation.
///
/// This is neither a receipt nor proof of authorship. A writer with the same
/// operation ID could commit different contents. Verify the source and actual
/// result independently. Do not give the key to clients, plugins or models.
#[derive(Serialize, Clone, PartialEq, Eq)]
#[serde(transparent)]
pub struct ReplyAnchor(Record);

impl ReplyAnchor {
    pub(super) fn reserve(session: &Session, operation: String) -> Result<Self, Error> {
        let entries = session.since(0)?;
        if entries.iter().any(|entry| entry.op == operation) {
            return Err(Error::Conflict);
        }
        let prefix = HistoryCheckpoint::capture(
            session.binding(),
            session.ancestry(),
            entries,
            session.managed_from(),
        )?;
        Ok(Self(Record {
            format: FORMAT,
            prefix,
            operation,
        }))
    }

    /// Number of local entries already committed at the sampling boundary.
    pub fn head(&self) -> u64 {
        self.0.prefix.revision()
    }

    /// Find the corresponding local assistant entry, borrowing only the snapshot.
    ///
    /// Returns None if nothing followed the prefix or the turn ended without
    /// that reply. A divergent selection or a misplaced operation gives
    /// [Error::Stale]. Encoding the prefix can fail with [Error::Io].
    /// Work is linear in the history. Run off the UI thread.
    ///
    /// No result proves remote delivery, durability, permission or tool success.
    /// Never retry or advance work solely on the basis of this lookup.
    pub fn locate<'s>(&self, snapshot: &'s SessionSnapshot) -> Result<Option<&'s Entry>, Error> {
        let next = snapshot.since_checkpoint(&self.0.prefix)?.first();
        // Replay enforces unique local operation IDs. A matching ID elsewhere
        // is a conflict even if this turn ended without an assistant entry.
        if let Some(entry) = snapshot.find(&self.0.operation) {
            if entry.sequence == self.head() + 1 && matches!(entry.action, Action::Assistant { .. })
            {
                return Ok(Some(entry));
            }
            return Err(Error::Stale);
        }
        match next.map(|entry| &entry.action) {
            None | Some(Action::Interrupt | Action::Finish { .. }) => Ok(None),
            _ => Err(Error::Stale),
        }
    }
}

impl<'de> Deserialize<'de> for ReplyAnchor {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        let record: Record = progress::object(decoder)?;
        let id = Uuid::parse_str(&record.operation)
            .map_err(|_| de::Error::custom("invalid reply operation"))?;
        if record.format != FORMAT
            || record.prefix.revision() == 0
            || id.get_version_num() != 4
            || id.get_variant() != Variant::RFC4122
            || id.to_string() != record.operation
        {
            return Err(de::Error::custom("invalid reply anchor"));
        }
        Ok(Self(record))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::Binding;

    #[test]
    fn replay_cannot_admit_a_second_instance_of_the_reserved_operation() {
        let binding = Binding {
            session: "reply".into(),
            product: "report".into(),
            workspace: "office".into(),
            model: "local".into(),
        };
        let mut entries = vec![
            Entry {
                sequence: 1,
                op: "user/ask".into(),
                action: Action::Begin {
                    prompt: "list".into(),
                },
            },
            Entry {
                sequence: 2,
                op: "67891012-3456-4abc-b123-000000000001".into(),
                action: Action::Assistant {
                    text: "one".into(),
                    calls: vec![],
                },
            },
        ];
        let mut next = entries[1].clone();
        next.sequence = 3;
        entries.push(next);
        assert!(matches!(
            Session::replay(binding.clone(), entries.clone()),
            Err(Error::Corrupt)
        ));
        entries[2].op.push('x');
        assert!(Session::replay(binding, entries).is_ok());
    }
}
