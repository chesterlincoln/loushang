//! Prepare exact changes to one text file, for comparison or a separate write plan.
//!
//! These synchronous operations never authorize or execute a change. Keep
//! the source and original request inside the trusted host. Replacing either
//! requires a new decision, even when the resulting write version is equal.
use super::{Cancellation, Digest, Error, MAX_FILE, Operation, Plan, Snapshot, Workspace};

#[cfg(test)]
mod tests;

/// Original text and input fingerprint sampled together for one open workspace.
/// The source holds no locks. Other writers can invalidate it immediately.
pub struct Source {
    instance: uuid::Uuid,
    path: String,
    text: String,
    fingerprint: String,
}

impl Source {
    /// Exact project-relative grant name.
    pub fn path(&self) -> &str {
        &self.path
    }
    /// Original UTF-8, including any BOM and line endings. Treat as sensitive.
    pub fn text(&self) -> &str {
        &self.text
    }
    /// Covers every authorized input, excluding Git metadata. Sampling is
    /// sequential and does not guarantee a point-in-time view.
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }
}

/// One change in original file coordinates. Supply up to 64 sorted,
/// non-overlapping changes. Unspecified bytes are preserved exactly.
pub struct Replacement<'a> {
    /// Zero-based UTF-8 byte offset into the original text.
    pub byte: usize,
    /// Exact prior bytes. Only an empty source permits an empty anchor.
    pub expected: &'a str,
    /// Empty for deletion. To insert, retain an adjacent anchor here.
    pub text: &'a str,
}

fn active(cancel: &Cancellation) -> Result<(), Error> {
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    Ok(())
}

fn apply(original: &str, changes: &[Replacement<'_>]) -> Result<String, Error> {
    if changes.len() > 64 {
        return Err(Error::Limit);
    }
    if changes.is_empty() || (original.is_empty() && changes.len() != 1) {
        return Err(Error::Denied);
    }

    // Limit both borrowed payloads before examining their contents. A large
    // repeated slice must not make validation scan beyond the input budget.
    let (mut removed, mut inserted) = (0, 0);
    for change in changes {
        if change.expected.len() > MAX_FILE - removed || change.text.len() > MAX_FILE - inserted {
            return Err(Error::Limit);
        }
        removed += change.expected.len();
        inserted += change.text.len();
    }

    let mut end = 0;
    for change in changes {
        if change.byte < end
            || (!original.is_empty() && change.expected.is_empty())
            || change.expected == change.text
            || change.text.contains('\0')
            || change.expected.contains('\0')
        {
            return Err(Error::Denied);
        }
        let rest = original.get(change.byte..).ok_or(Error::Denied)?;
        if !rest.starts_with(change.expected) {
            return Err(Error::Conflict);
        }
        // Both offsets are now known UTF-8 boundaries inside original.
        end = change.byte + change.expected.len();
    }

    // Disjoint matched ranges cannot remove more than the original length.
    // Only the final length matters, even for adjacent insert and delete.
    let size = original.len() - removed + inserted;
    if size > MAX_FILE {
        return Err(Error::Limit);
    }
    let mut result = String::with_capacity(size);
    end = 0;
    for change in changes {
        result.push_str(&original[end..change.byte]);
        result.push_str(change.text);
        end = change.byte + change.expected.len();
    }
    result.push_str(&original[end..]);
    if result == original {
        return Err(Error::Denied);
    }
    Ok(result)
}

impl Workspace {
    fn edit_snapshot(&self, cancel: &Cancellation) -> Result<Snapshot, Error> {
        self.capture(|_, file| {
            active(cancel)?;
            let input = Self::read_input(&file)?;
            #[cfg(test)]
            tests::checkpoint(tests::Step::Sampled);
            active(cancel)?;
            Ok(input)
        })
    }

    /// Capture the original text for an existing writable grant. Preserve this
    /// exact source for planning. Never recapture on behalf of an old request.
    pub fn edit_source(&self, path: &str, cancel: &Cancellation) -> Result<Source, Error> {
        active(cancel)?;
        if !self.writable(path) {
            return Err(Error::Denied);
        }
        self.sample_source(path, cancel)
    }

    fn require_reader(&self) -> Result<(), Error> {
        if self.can_check() || self.grants.values().any(|writable| *writable) {
            return Err(Error::Denied);
        }
        Ok(())
    }

    /// Sample one granted file on a read-only, command-free workspace.
    /// Keep the source with its request. It does not authorize disclosure.
    pub fn copy_source(&self, path: &str, cancel: &Cancellation) -> Result<Source, Error> {
        active(cancel)?;
        self.require_reader()?;
        if !self.grants.contains_key(path) {
            return Err(Error::Denied);
        }
        self.sample_source(path, cancel)
    }

    fn sample_source(&self, path: &str, cancel: &Cancellation) -> Result<Source, Error> {
        let mut snapshot = self.edit_snapshot(cancel)?;
        let source = Source {
            instance: self.scope,
            path: path.to_owned(),
            text: snapshot.inputs.remove(path).ok_or(Error::Denied)?,
            fingerprint: format!("{:x}", snapshot.version.finalize()),
        };
        active(cancel)?;
        Ok(source)
    }

    /// Prepare one ordinary Write plan. Reject stale inputs and mismatched
    /// expected text with Conflict. A valid plan still needs independent
    /// approval, a recorded intent and the normal Workspace::execute checks.
    pub fn plan_edit(
        &self,
        source: &Source,
        changes: &[Replacement<'_>],
        cancel: &Cancellation,
    ) -> Result<Plan, Error> {
        active(cancel)?;
        if source.instance != self.scope || !self.writable(source.path()) {
            return Err(Error::Denied);
        }
        let (text, current) = self.recheck(source, changes, cancel)?;
        let operation = Operation::Write {
            path: source.path.clone(),
            text,
        };
        let plan = self.plan_from(current, operation)?;
        #[cfg(test)]
        tests::checkpoint(tests::Step::Planned);
        active(cancel)?;
        Ok(plan)
    }

    /// Return an in-memory comparison copy only. No plan, publication or
    /// lock. Even a successful sample may already be stale. Keep the original
    /// for comparison and confirm recipient and permission before delivery.
    pub fn prepare_copy(
        &self,
        source: &Source,
        changes: &[Replacement<'_>],
        cancel: &Cancellation,
    ) -> Result<String, Error> {
        active(cancel)?;
        self.require_reader()?;
        if self.scope != source.instance {
            return Err(Error::Denied);
        }
        let (text, current) = self.recheck(source, changes, cancel)?;
        if current.size - source.text().len() + text.len() > super::TOTAL {
            return Err(Error::Limit);
        }
        Ok(text)
    }

    fn recheck(
        &self,
        source: &Source,
        changes: &[Replacement<'_>],
        cancel: &Cancellation,
    ) -> Result<(String, Snapshot), Error> {
        let text = apply(source.text(), changes)?;
        active(cancel)?;
        let current = self.edit_snapshot(cancel)?;
        if format!("{:x}", current.version.clone().finalize()) != source.fingerprint {
            return Err(Error::Conflict);
        }
        active(cancel)?;
        Ok((text, current))
    }
}
