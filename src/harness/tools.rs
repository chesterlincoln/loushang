//! One trusted writer selects the tools for a session. No execution or approval.
//!
//! Read the three projections from one [View]. A product supplies the defaults
//! and publishes the full inventory, including disallowed
//! entries. The host must check who may edit, publish or reset before calling.
//! The selection is local to this writer and is not saved in the session log.
use std::{fmt, sync::Arc};

const MAX_ITEMS: usize = 128;

/// A local tool name and source label, each 1–64 ASCII letters, digits, '-' or '_'.
#[derive(Clone)]
pub struct Registration {
    pub name: String,
    pub source: String,
    /// Exposure policy only. Absent permission must be represented as false.
    pub allowed: bool,
}

/// Failed updates leave the previous view current.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Duplicate,
    Limit,
    Stale,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Invalid => "工具名或来源代号无效",
            Self::Duplicate => "登记表中的工具名重复",
            Self::Limit => "工具选择超出容量或修订已耗尽",
            Self::Stale => "工具视图不属于当前版本，请重新读取",
        })
    }
}

impl std::error::Error for Error {}

/// The user's intent for logical names, including tools not yet registered.
pub enum Change<'a> {
    Enable(&'a str),
    Disable(&'a str),
    /// Clear one override without changing the mode.
    Reset(&'a str),
    /// Replace explicit enables in order. An empty list selects no tools.
    Only(&'a [&'a str]),
    /// Discard all overrides and inherit the session's original defaults.
    ResetAll,
}

#[derive(Clone, Default, PartialEq)]
struct Intent {
    only: bool,
    enabled: Vec<String>,
    disabled: Vec<String>,
}

struct State {
    defaults: Arc<[String]>,
    table: Arc<[Registration]>,
    intent: Intent,
    revision: u64,
}

/// An immutable snapshot. Drop old views when done to release their contents.
#[derive(Clone)]
pub struct View {
    state: Arc<State>,
}

impl View {
    /// For display within one writer. A number alone cannot identify a snapshot.
    pub fn revision(&self) -> u64 {
        self.state.revision
    }

    pub fn registered(&self) -> &[Registration] {
        &self.state.table
    }

    pub fn defaults(&self) -> &[String] {
        &self.state.defaults
    }

    /// Explicit enables. See [Self::active] for the effective selection.
    pub fn enabled(&self) -> &[String] {
        &self.state.intent.enabled
    }

    pub fn disabled(&self) -> &[String] {
        &self.state.intent.disabled
    }

    pub fn only(&self) -> bool {
        self.state.intent.only
    }

    /// Permitted names in registration order, regardless of user intent.
    pub fn allowed(&self) -> Vec<&str> {
        self.registered()
            .iter()
            .filter(|row| row.allowed)
            .map(|row| row.name.as_str())
            .collect()
    }

    /// Defaults first unless in explicit-only mode. Keep pending and denied names.
    pub fn requested(&self) -> Vec<&str> {
        let mut result = Vec::new();
        if !self.only() {
            for name in self.defaults() {
                if !self.disabled().contains(name) {
                    result.push(name.as_str());
                }
            }
        }
        for name in self.enabled() {
            if !result.contains(&name.as_str()) {
                result.push(name);
            }
        }
        result
    }

    /// Session candidates in request order. This grants no permission to execute.
    pub fn active(&self) -> Vec<&str> {
        let allowed = self.allowed();
        self.requested()
            .into_iter()
            .filter(|name| allowed.contains(name))
            .collect()
    }
}

fn validate(id: &str) -> Result<(), Error> {
    if !(1..=64).contains(&id.len())
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
    {
        return Err(Error::Invalid);
    }
    Ok(())
}

pub(super) fn check_limit(count: usize) -> Result<(), Error> {
    if count > MAX_ITEMS {
        return Err(Error::Limit);
    }
    Ok(())
}

// The small hard bound keeps ordered membership checks cheap.
fn set(names: &mut Vec<String>, name: &str, selected: bool) {
    if !selected {
        names.retain(|n| n != name);
    } else if !names.iter().any(|n| n == name) {
        names.push(name.to_owned());
    }
}

fn unique(names: &[&str]) -> Result<Vec<String>, Error> {
    check_limit(names.len())?;
    let mut result = Vec::new();
    for &name in names {
        validate(name)?;
        set(&mut result, name, true);
    }
    Ok(result)
}

impl Intent {
    fn apply(&mut self, change: Change<'_>) -> Result<(), Error> {
        use Change::*;
        match change {
            ResetAll => *self = Self::default(),
            Only(names) => {
                self.enabled = unique(names)?;
                self.disabled.retain(|name| !self.enabled.contains(name));
                self.only = true;
            }
            Enable(name) | Disable(name) | Reset(name) => {
                validate(name)?;
                set(&mut self.enabled, name, matches!(change, Enable(_)));
                set(&mut self.disabled, name, matches!(change, Disable(_)));
            }
        }
        check_limit(self.enabled.len() + self.disabled.len())
    }
}

/// Own one per session. Serialize writes and retain the view used to make each decision.
pub struct Selection {
    current: Arc<State>,
}

impl Selection {
    /// Bind up to 128 default names, taking their first positions. Start with no registrations.
    pub fn new(defaults: &[&str]) -> Result<Self, Error> {
        Ok(Self {
            current: Arc::new(State {
                defaults: unique(defaults)?.into(),
                table: Arc::default(),
                intent: Intent::default(),
                revision: 0,
            }),
        })
    }

    pub fn view(&self) -> View {
        View {
            state: self.current.clone(),
        }
    }

    pub(super) fn check(&self, expected: &View) -> Result<(), Error> {
        if !Arc::ptr_eq(&self.current, &expected.state) {
            return Err(Error::Stale);
        }
        Ok(())
    }

    /// Publish at most 128 distinct registrations. Even identical rows may
    /// represent new execution bindings, so every publication invalidates old views.
    pub fn publish(&mut self, expected: &View, table: &[Registration]) -> Result<View, Error> {
        self.check(expected)?;
        check_limit(table.len())?;
        for (i, row) in table.iter().enumerate() {
            validate(&row.name)?;
            validate(&row.source)?;
            if table[..i].iter().any(|other| other.name == row.name) {
                return Err(Error::Duplicate);
            }
        }
        self.commit(table.into(), self.current.intent.clone())
    }

    /// At most 128 names per input and 128 explicit overrides in total.
    /// Repeating an unchanged intent keeps the same view current.
    pub fn edit(&mut self, expected: &View, change: Change<'_>) -> Result<View, Error> {
        self.check(expected)?;
        let mut intent = self.current.intent.clone();
        intent.apply(change)?;
        if intent == self.current.intent {
            return Ok(self.view());
        }
        self.commit(self.current.table.clone(), intent)
    }

    fn commit(&mut self, table: Arc<[Registration]>, intent: Intent) -> Result<View, Error> {
        let revision = self.current.revision.checked_add(1).ok_or(Error::Limit)?;
        self.current = Arc::new(State {
            revision,
            defaults: self.current.defaults.clone(),
            table,
            intent,
        });
        Ok(self.view())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exhaustion_rejects_both_updates_without_replacing_the_view() {
        let mut writer = Selection::new(&["read"]).unwrap();
        Arc::get_mut(&mut writer.current).unwrap().revision = u64::MAX - 1;
        let last = writer.publish(&writer.view(), &[]).unwrap();
        assert_eq!(last.revision(), u64::MAX);
        assert_eq!(
            writer.edit(&last, Change::Disable("read")).err(),
            Some(Error::Limit)
        );
        assert_eq!(writer.publish(&last, &[]).err(), Some(Error::Limit));
        assert!(Arc::ptr_eq(&last.state, &writer.current));
        assert_eq!(writer.view().requested(), ["read"]);
    }

    #[test]
    fn old_state_is_released_with_its_last_reader() {
        let mut writer = Selection::new(&[]).unwrap();
        let previous = writer.view();
        let weak = Arc::downgrade(&previous.state);
        writer.edit(&previous, Change::Enable("read")).unwrap();
        drop(writer);
        assert_eq!(previous.revision(), 0);
        drop(previous);
        assert!(weak.upgrade().is_none());
    }
}
