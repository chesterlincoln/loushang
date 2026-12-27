//! Version 9 marks the first governed local operation. Older lookalike keys
//! before that boundary never confer provenance.
use super::valid;
use crate::harness::{Action, Ancestor, Entry, Error};
use std::collections::HashSet;

pub(in crate::harness) const FORMAT: u32 = 9;

pub(in crate::harness) fn managed(ancestors: &[Ancestor], first: Option<u64>) -> bool {
    first.is_some() || ancestors.iter().any(|a| a.managed_from.is_some())
}

pub(super) fn valid_text(text: &str) -> bool {
    text.len() <= 16384 && !text.trim().is_empty()
}

pub(super) fn valid_key(id: &str, old: u64, next: u64, choice: &str) -> bool {
    valid(id) && valid(choice) && next > old
}

pub(super) fn occupied(entries: &[Entry], id: &str) -> bool {
    let prefix = format!("resume/1/{id}/");
    let original = format!("user/{id}");
    entries
        .iter()
        .any(|entry| entry.op.starts_with(&prefix) || entry.op == original)
}

fn generation(value: &str) -> Result<u64, Error> {
    let n = value.parse::<u64>().map_err(|_| Error::Corrupt)?;
    if n.to_string() != value {
        return Err(Error::Corrupt);
    }
    Ok(n)
}

fn identity(entry: &Entry) -> Result<(&str, u64, u64), Error> {
    let Action::Begin { prompt } = &entry.action else {
        return Err(Error::Corrupt);
    };
    let mut parts = entry.op.split('/');
    let fields: [_; 6] = std::array::from_fn(|_| parts.next());
    let [
        Some("resume"),
        Some("1"),
        Some(id),
        Some(old),
        Some(next),
        Some(choice),
    ] = fields
    else {
        return Err(Error::Corrupt);
    };
    if parts.next().is_some() || !valid_text(prompt) {
        return Err(Error::Corrupt);
    }
    let (old, next) = (generation(old)?, generation(next)?);
    if !valid_key(id, old, next, choice) {
        return Err(Error::Corrupt);
    }
    Ok((id, old, next))
}

pub(in crate::harness) fn validate(entries: &[Entry], first: Option<u64>) -> Result<u64, Error> {
    let Some(first) = first else { return Ok(0) };
    if !(1..=entries.len() as u64).contains(&first) {
        return Err(Error::Corrupt);
    }
    let mut used = HashSet::new();
    let mut latest = 0;
    for item in &entries[(first - 1) as usize..] {
        if item.sequence != first && !item.op.starts_with("resume/") {
            continue;
        }
        let (id, old, next) = identity(item)?;
        if old < latest || !used.insert(id) {
            return Err(Error::Corrupt);
        }
        latest = next;
    }
    Ok(latest)
}

#[cfg(test)]
#[test]
fn reject_malformed_identity_and_duplicate_commands() {
    let make = |sequence, op: &str| Entry {
        sequence,
        op: op.into(),
        action: Action::Begin {
            prompt: "new".into(),
        },
    };
    let entry = make(1, "resume/1/a/5/6/demo");
    for bad in [
        "resume/1/b/5/7/demo",
        "resume/1/b/06/7/demo",
        "resume/1/b/6/6/demo",
        "resume/1/a/6/7/demo",
        "resume/1/b/6/7/demo/",
        "resume/2/b/6/7/demo",
        "resume/1/b/6/18446744073709551616/demo",
    ] {
        assert_eq!(
            validate(&[entry.clone(), make(2, bad)], Some(1)),
            Err(Error::Corrupt)
        );
    }
}
