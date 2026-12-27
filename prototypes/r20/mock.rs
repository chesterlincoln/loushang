use super::{Action, Error, SessionSnapshot};
use crate::harness::Binding;

impl SessionSnapshot {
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
        if !super::valid(name) || !(1..=256).contains(&op.len()) {
            return Err(Error::Invalid);
        }
        let Some(entry) = self.find(op) else {
            return Ok(None);
        };
        let action = Action::Rename {
            expected,
            name: name.to_owned(),
        };
        if entry.action != action {
            return Err(Error::Conflict);
        }
        Ok(Some(entry.sequence))
    }
}
