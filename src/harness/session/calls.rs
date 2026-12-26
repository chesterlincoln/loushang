//! Check borrowed candidate names against this session's committed full keys.
use super::{Error, Session, Source};
use std::collections::HashSet;

fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

fn protocol(key: &str) -> Option<&str> {
    let (id, request) = key.split_once('.')?;
    (digest(id) && digest(request)).then_some(id)
}

impl Session {
    pub(super) fn validate_calls(&self, calls: &[String], source: Source) -> Result<(), Error> {
        let mut full = HashSet::new();
        let mut protocols = HashSet::new();
        for key in calls {
            if key.is_empty() || key.len() > 512 || self.ids.contains(key) || !full.insert(key) {
                return Err(Error::Conflict);
            }
            if source == Source::Live
                && let Some(id) = protocol(key)
                && !protocols.insert(id)
            {
                return Err(Error::Conflict);
            }
        }
        if !protocols.is_empty()
            && self
                .ids
                .iter()
                .filter_map(|k| protocol(k))
                .any(|id| protocols.contains(id))
        {
            return Err(Error::Conflict);
        }
        Ok(())
    }

    /// Preserve the driver's stricter historical prefix rule, including
    /// noncanonical local names. Session itself reserves only complete shapes.
    pub(in crate::harness) fn reuses_driver_id(&self, calls: &[String]) -> bool {
        fn prefix(key: &str) -> &str {
            key.split_once('.').map_or(key, |(id, _)| id)
        }

        let candidates: HashSet<_> = calls.iter().map(|key| prefix(key)).collect();
        !candidates.is_empty() && self.ids.iter().any(|old| candidates.contains(prefix(old)))
    }
}
