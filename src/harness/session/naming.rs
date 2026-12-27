//! Session metadata is part of the same ordered history and operation index.
use super::{Action, Binding, Entry, Error, Receipt, Session, SessionSnapshot, valid_operation};

pub(super) fn valid(name: &str) -> bool {
    name.len() <= 256 * 4
        && name.trim() == name
        && !name.is_empty()
        && name.chars().take(257).count() <= 256
        && !name
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

fn title(entries: &[Entry]) -> Option<&str> {
    entries.iter().rev().find_map(|entry| match &entry.action {
        Action::Rename { name, .. } => Some(name.as_str()),
        _ => None,
    })
}

impl Session {
    /// The last recorded title. Escape before display. Never use it as an identifier.
    pub fn title(&self) -> Option<&str> {
        title(&self.log)
    }

    /// Rename an idle session at the selected revision. Supply the same operation,
    /// revision and trimmed name to retry without overwriting subsequent changes.
    pub fn rename(&mut self, op: &str, expected: u64, name: &str) -> Result<Receipt, Error> {
        let name = name.trim();
        if !valid(name) {
            self.verify_owner()?;
            return Err(Error::Invalid);
        }
        self.append(
            op,
            Action::Rename {
                expected,
                name: name.into(),
            },
        )
    }
}
impl SessionSnapshot {
    /// The last title visible at this revision. No title is represented by None.
    pub fn title(&self) -> Option<&str> {
        title(&self.entries)
    }

    /// Locate an exact local rename in this visible version. Only for a trusted
    /// host that verified the original source and full history access separately.
    /// A match does not prove durable publication. None is not permission to retry.
    /// Use [Self::title] on the same snapshot for the current title.
    pub fn rename_sequence(
        &self,
        binding: &Binding,
        op: &str,
        expected: u64,
        name: &str,
    ) -> Result<Option<u64>, Error> {
        if self.binding() != binding {
            return Err(Error::Binding);
        }
        let name = name.trim();
        if !valid(name) || !valid_operation(op) {
            return Err(Error::Invalid);
        }
        let Some(entry) = self.find(op) else {
            return Ok(None);
        };
        match &entry.action {
            Action::Rename {
                expected: revision,
                name: saved,
            } if *revision == expected && saved == name => Ok(Some(entry.sequence)),
            _ => Err(Error::Conflict),
        }
    }
}
#[cfg(test)]
#[test]
fn failed_sync_of_title_preserves_the_previous_view_until_reopen() {
    let (dir, b, mut s) = super::pending_save();
    s.recover().unwrap();
    s.rename("one", 4, "before").unwrap();
    s.disk.as_mut().unwrap().fail_sync = true;
    assert_eq!(s.rename("two", 5, "after"), Err(Error::Io));
    assert_eq!(s.title(), Some("before"));
    assert_eq!(s.rename("two", 5, "after"), Err(Error::Io));
    drop(s);
    let view = Session::inspect(dir.path(), &b).unwrap().unwrap();
    assert_eq!(view.rename_sequence(&b, "two", 5, "after"), Ok(Some(6)));
    let mut s = Session::open(dir.path(), b).unwrap();
    assert_eq!(s.title(), Some("after"));
    assert!(!s.rename("two", 5, "after").unwrap().fresh);
    assert_eq!(s.since(5).unwrap().len(), 1);
}
