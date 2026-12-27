//! Historical segments have their own sequence and operation namespaces.
//! They never enter the live transition log or the local operation index.
use super::{Binding, Digest, Entry, Error, Sha256, Storage, valid_id};
use crate::harness::{Action, Session, SessionSnapshot, State};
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
        let n = match point {
            ForkPoint::Tip => revision,
            ForkPoint::Before(n) if (1..=revision).contains(&n) => n - 1,
            ForkPoint::At(n) if (1..=revision).contains(&n) => n,
            _ => return Err(Error::Invalid),
        };
        if self.ancestry.len() >= DEPTH {
            return Err(Error::Capacity);
        }
        self.entries.truncate(n as usize);
        let session = std::mem::replace(&mut self.binding.session, id.to_owned());
        self.ancestry.push(Ancestor {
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
    format: u32,
    digest: String,
    binding: Cow<'a, Binding>,
    ancestors: Cow<'a, [Ancestor]>,
    entries: Cow<'a, [Entry]>,
}
fn checksum(b: &Binding, a: &[Ancestor], e: &[Entry]) -> Result<String, Error> {
    let mut digest = Sha256::new();
    serde_json::to_writer(&mut digest, &(4, b, a, e)).map_err(|_| Error::Io)?;
    Ok(format!("{:x}", digest.finalize()))
}

pub(super) fn encode(b: &Binding, a: &[Ancestor], e: &[Entry]) -> Result<Vec<u8>, Error> {
    let log = Branched {
        format: 4,
        digest: checksum(b, a, e)?,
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
    if ancestry.is_empty()
        || ancestry.len() > DEPTH
        || log.digest != checksum(&binding, &ancestry, &entries)?
    {
        return Err(Error::Corrupt);
    }
    if entries
        .iter()
        .any(|e| matches!(e.action, Action::Resolve { .. } | Action::Input(_)))
    {
        return Err(Error::Version);
    }
    // The empty child plus the whole archive must fit the original branch budget.
    encode(&binding, &ancestry, &[])?;
    let mut seen = HashSet::from([binding.session.as_str()]);
    for segment in &ancestry {
        // At most Interrupt, Note, Settled may follow the ordinary record quota.
        if !valid_id(&segment.session)
            || !seen.insert(segment.session.as_str())
            || segment.revision > 8195
            || segment.revision < segment.entries.len() as u64
            || segment
                .entries
                .iter()
                .any(|e| matches!(e.action, Action::Resolve { .. } | Action::Input(_)))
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
    }
    Ok(super::History {
        binding,
        ancestry,
        entries,
    })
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
