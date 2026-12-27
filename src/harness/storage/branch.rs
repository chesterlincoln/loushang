//! Historical segments have their own sequence and operation namespaces.
//! They never enter the live transition log or the local operation index.
use super::{Binding, Digest, Entry, Error, Sha256, Storage, valid_id};
use crate::harness::{Action, Session, SessionSnapshot, State, continuation};
use serde::{Deserialize, Serialize};
use std::{borrow::Cow, collections::HashSet};

const DEPTH: usize = 32;
const INITIAL_LIMIT: usize = 16 * 1024 * 1024;

/// Select a position in the parent's own log, starting at sequence one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForkPoint {
    /// The whole selected revision, including an empty one.
    Tip,
    /// Exclude this existing entry and everything after it.
    Before(u64),
    /// Include this existing entry, but nothing after it.
    At(u64),
}

/// A private historical prefix, never a receipt for the current session.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ancestor {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::harness) managed_from: Option<u64>,
    session: String,
    revision: u64,
    entries: Vec<Entry>,
}
impl Ancestor {
    pub fn session(&self) -> &str {
        &self.session
    }
    /// Local length of the parent when selected. The copied count is entries().len().
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// Original sequence numbers and operation IDs. May contain sensitive data.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
}

impl ForkPoint {
    fn prefix(self, revision: u64) -> Result<u64, Error> {
        Ok(match self {
            ForkPoint::Tip => revision,
            ForkPoint::Before(n) if (1..=revision).contains(&n) => n - 1,
            ForkPoint::At(n) if (1..=revision).contains(&n) => n,
            _ => return Err(Error::Invalid),
        })
    }
}

impl SessionSnapshot {
    /// Oldest first. Not included in revision, since, find, title or model input.
    pub fn ancestry(&self) -> &[Ancestor] {
        &self.ancestry
    }

    pub(super) fn split_branch(
        mut self,
        point: ForkPoint,
        id: &str,
    ) -> Result<(Binding, Vec<Ancestor>), Error> {
        if matches!(self.state, State::Executing(_) | State::Unresolved(_)) {
            return Err(Error::State);
        }
        if self.references_inputs() {
            return Err(Error::Version);
        }
        if !valid_id(id) {
            return Err(Error::Binding);
        }
        if self.binding.session == id || self.ancestry.iter().any(|a| a.session == id) {
            return Err(Error::Conflict);
        }
        let revision = self.revision();
        let n = point.prefix(revision)?;
        if self.ancestry.len() >= DEPTH {
            return Err(Error::Capacity);
        }
        self.entries.truncate(n as usize);
        let session = std::mem::replace(&mut self.binding.session, id.to_owned());
        self.ancestry.push(Ancestor {
            managed_from: self.managed_from.filter(|start| *start <= n),
            session,
            revision,
            entries: self.entries,
        });
        Ok((self.binding, self.ancestry))
    }
}
impl Storage {
    pub(in crate::harness) fn ancestry(&self) -> &[Ancestor] {
        &self.ancestry
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Branched<'a> {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    managed_from: Option<u64>,
    format: u32,
    digest: String,
    binding: Cow<'a, Binding>,
    ancestors: Cow<'a, [Ancestor]>,
    entries: Cow<'a, [Entry]>,
}
fn version(ancestors: &[Ancestor], first: Option<u64>) -> u32 {
    if continuation::managed(ancestors, first) {
        continuation::FORMAT
    } else {
        4
    }
}
fn checksum(b: &Binding, a: &[Ancestor], e: &[Entry], first: Option<u64>) -> Result<String, Error> {
    let mut digest = Sha256::new();
    let v = version(a, first);
    if v == 4 {
        serde_json::to_writer(&mut digest, &(4, b, a, e))
    } else {
        serde_json::to_writer(&mut digest, &(v, b, a, e, first))
    }
    .map_err(|_| Error::Io)?;
    Ok(format!("{:x}", digest.finalize()))
}

pub(super) fn encode(b: &Binding, a: &[Ancestor], e: &[Entry]) -> Result<Vec<u8>, Error> {
    encode_history(b, a, e, None)
}

pub(super) fn encode_history(
    b: &Binding,
    a: &[Ancestor],
    e: &[Entry],
    first: Option<u64>,
) -> Result<Vec<u8>, Error> {
    let log = Branched {
        managed_from: first,
        format: version(a, first),
        digest: checksum(b, a, e, first)?,
        binding: Cow::Borrowed(b),
        ancestors: Cow::Borrowed(a),
        entries: Cow::Borrowed(e),
    };
    let bytes = serde_json::to_vec(&log).map_err(|_| Error::Io)?;
    if e.is_empty() && bytes.len() > INITIAL_LIMIT {
        return Err(Error::Capacity);
    }
    Ok(bytes)
}

pub(super) fn decode(bytes: &[u8], expected: Option<&Binding>) -> Result<super::History, Error> {
    // A syntactically valid envelope with a different v4 schema is unsupported.
    let log: Branched = serde_json::from_slice(bytes).map_err(|_| Error::Version)?;
    let binding = log.binding.into_owned();
    super::validate(&binding)?;
    if expected.is_some_and(|b| b != &binding) {
        return Err(Error::Binding);
    }
    let ancestry = log.ancestors.into_owned();
    let entries = log.entries.into_owned();
    if log.format != version(&ancestry, log.managed_from)
        || log.digest != checksum(&binding, &ancestry, &entries, log.managed_from)?
    {
        return Err(Error::Corrupt);
    }
    let history = super::History {
        binding,
        ancestry,
        entries,
        managed_from: log.managed_from,
    };
    validate_contents(&history)?;
    Ok(history)
}

fn validate_contents(history: &super::History) -> Result<(), Error> {
    let super::History {
        binding,
        entries,
        ancestry,
        managed_from,
    } = history;
    continuation::validate(entries, *managed_from)?;
    if ancestry.is_empty() {
        if managed_from.is_none() {
            return Err(Error::Corrupt);
        }
        if entries
            .iter()
            .any(|e| matches!(e.action, Action::Resolve { .. }))
        {
            return Err(Error::Version);
        }
    } else {
        validate_branch(binding, ancestry, entries)?;
    }
    Ok(())
}

fn validate_branch(
    binding: &Binding,
    ancestry: &[Ancestor],
    entries: &[Entry],
) -> Result<(), Error> {
    if ancestry.len() > DEPTH {
        return Err(Error::Corrupt);
    }
    if unsupported(entries) {
        return Err(Error::Version);
    }
    encode(binding, ancestry, &[])?;
    let mut seen = HashSet::from([binding.session.as_str()]);
    for segment in ancestry {
        if !seen.insert(segment.session.as_str()) {
            return Err(Error::Corrupt);
        }
        validate_segment(binding, segment)?;
    }
    Ok(())
}

fn validate_segment(binding: &Binding, segment: &Ancestor) -> Result<(), Error> {
    continuation::validate(&segment.entries, segment.managed_from)?;
    // At most Interrupt, Note, Settled may follow the ordinary record quota.
    if !valid_id(&segment.session)
        || segment.revision > 8195
        || segment.revision < segment.entries.len() as u64
        || unsupported(&segment.entries)
    {
        return Err(Error::Corrupt);
    }
    let mut parent = binding.clone();
    parent.session = segment.session.clone();
    let checked = Session::replay(parent, segment.entries.clone())?;
    if segment.revision == segment.entries.len() as u64
        && matches!(checked.state(), State::Executing(_) | State::Unresolved(_))
    {
        return Err(Error::Corrupt);
    }
    Ok(())
}

fn unsupported(entries: &[Entry]) -> bool {
    entries
        .iter()
        .any(|e| matches!(e.action, Action::Resolve { .. } | Action::Input(_)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn valid_digest_cannot_authorize_invalid_archive() {
        let b = Binding {
            session: "child".into(),
            product: "notes".into(),
            model: "local".into(),
            workspace: "lab".into(),
        };
        let mut a = Ancestor {
            managed_from: None,
            session: "parent".into(),
            revision: 1,
            entries: vec![Entry {
                sequence: 1,
                op: "op".into(),
                action: Action::Begin { prompt: "x".into() },
            }],
        };
        let check = |segments: &[Ancestor]| {
            let bytes = encode(&b, segments, &[]).unwrap();
            super::super::parse_log(&bytes, None).err()
        };
        assert_eq!(check(&[]), Some(Error::Corrupt));
        assert!(check(&[a.clone()]).is_none());
        assert_eq!(check(&[a.clone(), a.clone()]), Some(Error::Corrupt));
        a.session = b.session.clone();
        assert_eq!(check(&[a.clone()]), Some(Error::Corrupt));
        a.session = "parent".into();
        a.revision = 0;
        assert_eq!(check(&[a.clone()]), Some(Error::Corrupt));
        a.revision = 1;
        a.entries[0].sequence = 2;
        assert_eq!(check(&[a.clone()]), Some(Error::Corrupt));
        a.entries[0].sequence = 1;
        a.entries[0].action = Action::Interrupt;
        assert_eq!(check(&[a]), Some(Error::Corrupt));
    }
}
