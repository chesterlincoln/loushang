//! Single writer. Commit a validated transition before publishing its receipt.
use super::*;
use Action::*;
use std::collections::HashMap;

mod calls;
pub mod inputs;
mod naming;
mod recovery;
pub use recovery::ExecutionRecovery;
mod settlement;
pub use settlement::{Confirmation, Execution};

// An old format may contain distinct full keys with the same protocol ID.
// Only the entry currently being replayed may use that compatibility rule.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Live,
    Replay,
}

pub struct Session {
    inputs: Option<inputs::Cache>,
    claimed: bool,
    disk: Option<storage::Storage>,
    poisoned: bool,
    full: bool,
    expired: Option<u64>,
    binding: Binding,
    log: Vec<Entry>,
    state: State,
    operations: HashMap<String, usize>,
    ids: HashSet<String>,
    queue: VecDeque<String>,
    // Last to drop. A supervisor cannot collect before disk releases the writer.
    recovery: Option<recovery::Registration>,
}
impl Session {
    fn memory(binding: Binding) -> Self {
        Self {
            claimed: false,
            recovery: None,
            inputs: None,
            disk: None,
            poisoned: false,
            full: false,
            expired: None,
            binding,
            log: vec![],
            state: State::Idle,
            operations: HashMap::new(),
            ids: HashSet::new(),
            queue: VecDeque::new(),
        }
    }
    /// Open a session in an existing private (0700) local directory.
    /// Replay validates every transition but never reissues authority.
    pub fn open(
        dir: impl AsRef<std::path::Path>,
        binding: Binding,
    ) -> std::result::Result<Self, Error> {
        let mut disk = storage::Storage::open(dir.as_ref(), &binding)?;
        let entries = disk.load(&binding)?;
        Self::attach(disk, binding, entries)
    }

    pub(super) fn attach(
        disk: storage::Storage,
        binding: Binding,
        entries: Vec<Entry>,
    ) -> std::result::Result<Self, Error> {
        let mut s = Self::replay(binding, entries)?;
        if s.log
            .iter()
            .any(|entry| matches!(entry.action, Resolve { .. }))
        {
            return Err(Error::Version);
        }
        s.disk = Some(disk);
        s.recover()?;
        Ok(s)
    }
    pub(super) fn snapshot(
        history: storage::History,
    ) -> std::result::Result<SessionSnapshot, Error> {
        let s = Self::replay(history.binding, history.entries)?;
        Ok(SessionSnapshot {
            ancestry: history.ancestry,
            binding: s.binding,
            state: s.state,
            entries: s.log,
        })
    }
    /// Sensitive historical segments in oldest-first order, separate from local execution.
    pub fn ancestry(&self) -> &[Ancestor] {
        self.disk.as_ref().map_or(&[], storage::Storage::ancestry)
    }
    pub(super) fn replay(
        binding: Binding,
        entries: Vec<Entry>,
    ) -> std::result::Result<Self, Error> {
        let mut s = Self::memory(binding);
        for entry in entries {
            let r = s
                .transition(&entry.op, entry.action, Source::Replay)
                .map_err(|_| Error::Corrupt)?;
            if !r.fresh || r.sequence != entry.sequence {
                return Err(Error::Corrupt);
            }
        }
        Ok(s)
    }
    pub fn binding(&self) -> &Binding {
        &self.binding
    }
    pub fn state(&self) -> &State {
        &self.state
    }
    pub fn since(&self, cursor: u64) -> std::result::Result<&[Entry], Error> {
        after(&self.log, cursor)
    }
    /// Latest committed position for an active sampling writer.
    pub(super) fn sampling_head(&mut self) -> std::result::Result<u64, Error> {
        self.verify_owner()?;
        if self.state != State::Running || !self.queue.is_empty() {
            return Err(Error::State);
        }
        self.log
            .last()
            .map(|entry| entry.sequence)
            .ok_or(Error::State)
    }

    pub(super) fn verify_owner(&mut self) -> std::result::Result<(), Error> {
        if self.poisoned
            || self
                .disk
                .as_ref()
                .is_some_and(|disk| disk.verify().is_err())
        {
            self.poisoned = true;
            return Err(Error::Io);
        }
        Ok(())
    }
    pub fn recover(&mut self) -> std::result::Result<(), Error> {
        self.verify_owner()?;
        if !matches!(self.state, State::Idle | State::Unresolved(_)) {
            self.apply(&uuid::Uuid::new_v4().to_string(), Interrupt)?;
        }
        Ok(())
    }
    /// Append an action from a trusted writer. Retrying the same operation and
    /// action returns the old position without authority. For governed calls,
    /// supply complete keys from [super::governance::call_key] in one batch.
    /// Reusing their protocol ID in this local session rejects the whole batch.
    pub fn apply(&mut self, op: &str, a: Action) -> std::result::Result<Receipt, Error> {
        if matches!(a, Rename { .. } | Settled { .. } | Resolve { .. }) {
            self.verify_owner()?;
            return Err(Error::Denied);
        }
        self.append(op, a)
    }
    fn append(&mut self, op: &str, a: Action) -> std::result::Result<Receipt, Error> {
        self.transition(op, a, Source::Live)
    }

    fn transition(
        &mut self,
        op: &str,
        a: Action,
        source: Source,
    ) -> std::result::Result<Receipt, Error> {
        self.verify_owner()?;
        if op.is_empty() || op.len() > 256 {
            return Err(Error::Invalid);
        }
        if let Some(&index) = self.operations.get(op) {
            let e = &self.log[index];
            return if e.action == a {
                Ok(Receipt {
                    sequence: e.sequence,
                    fresh: false,
                    authorized: false,
                })
            } else {
                Err(Error::Conflict)
            };
        }
        if (self.full || self.log.len() >= 8192)
            && !matches!(
                a,
                Interrupt
                    | Note { .. }
                    | Settled { .. }
                    | Resolve { .. }
                    | Finish { .. }
                    | Result { .. }
            )
        {
            return Err(Error::Capacity);
        }
        let sequence = self.log.len() as u64 + 1;
        let authorized = matches!(&a, Decide { approve: true, .. });
        let mut batch = vec![];
        let mut pop = false;
        let next = match (&self.state, &a) {
            (State::Idle, Rename { expected, name }) => {
                if *expected != sequence - 1 {
                    return Err(Error::Stale);
                }
                if !naming::valid(name) {
                    return Err(Error::Invalid);
                }
                State::Idle
            }
            (State::Idle, Begin { prompt }) if !prompt.trim().is_empty() => State::Running,
            (State::Running, Assistant { calls, .. }) if self.queue.is_empty() => {
                self.validate_calls(calls, source)?;
                batch = calls.clone();
                State::Running
            }
            (State::Running, Observe { call, .. }) if self.queue.front() == Some(call) => {
                pop = true;
                State::Running
            }
            (
                State::Running,
                Propose {
                    call,
                    summary,
                    version,
                    expires,
                },
            ) if self.queue.front() == Some(call)
                && !version.is_empty()
                && !summary.trim().is_empty()
                && *expires > 0 =>
            {
                State::Pending(sequence)
            }
            (
                State::Pending(n),
                Decide {
                    proposal,
                    approve,
                    version,
                    now,
                },
            ) if proposal == n => {
                let Propose {
                    call,
                    version: expected,
                    expires,
                    ..
                } = &self.log[(*n - 1) as usize].action
                else {
                    return Err(Error::State);
                };
                if !approve {
                    pop = true;
                    State::Running
                } else if now >= expires {
                    self.expired = Some(*n);
                    return Err(Error::Expired);
                } else if version != expected {
                    return Err(Error::Stale);
                } else if self.expired == Some(*n) {
                    return Err(Error::Expired);
                } else {
                    State::Executing(call.clone())
                }
            }
            (State::Executing(id), Result { call, .. }) if call == id => {
                pop = true;
                State::Running
            }
            (State::Executing(id), Interrupt) => State::Unresolved(id.clone()),
            (State::Unresolved(_), Resolve { note })
                if source == Source::Replay && !note.trim().is_empty() =>
            {
                State::Idle
            }
            (State::Unresolved(id), Note { note }) => {
                if note.trim().is_empty() || note.len() > 512 {
                    return Err(Error::Invalid);
                }
                if !matches!(self.log.last().map(|e| &e.action), Some(Interrupt)) {
                    return Err(Error::State);
                }
                State::Unresolved(id.clone())
            }
            (State::Unresolved(id), Settled { call, decision, .. }) if id == call => {
                // The only legal suffix is approval, interruption and at most one note.
                let original = self
                    .log
                    .iter()
                    .rev()
                    .find(|e| !matches!(e.action, Note { .. } | Interrupt));
                if !original.is_some_and(|entry| {
                    entry.sequence == *decision
                        && matches!(entry.action, Decide { approve: true, .. })
                }) {
                    return Err(Error::State);
                }
                State::Idle
            }
            (State::Running | State::Pending(_), Finish { success, .. })
                if !success || self.queue.is_empty() =>
            {
                State::Idle
            }
            (State::Running | State::Pending(_), Interrupt) => State::Idle,
            _ => return Err(Error::State),
        };
        self.log.push(Entry {
            sequence,
            op: op.into(),
            action: a,
        });
        if let Some(disk) = &mut self.disk
            && let Err(e) = disk.save(&self.binding, &self.log, self.log.last().map(|e| &e.action))
        {
            self.log.pop();
            self.full = e == Error::Capacity;
            self.poisoned = e != Error::Capacity;
            return Err(e);
        }
        self.operations.insert(op.into(), self.log.len() - 1);
        self.ids.extend(batch.iter().cloned());
        self.queue.extend(batch);
        if pop {
            self.queue.pop_front();
        }
        if next == State::Idle {
            self.queue.clear()
        }
        if authorized {
            self.claimed = false;
        }
        self.state = next;
        Ok(Receipt {
            sequence,
            fresh: true,
            authorized,
        })
    }
}

#[cfg(test)]
#[test]
fn failure_after_rename_never_reissues_permission() {
    let (dir, binding, mut s) = pending_save();
    s.disk.as_mut().unwrap().fail_sync = true;
    let a = Decide {
        proposal: 3,
        approve: true,
        version: "one".into(),
        now: 9,
    };
    assert_eq!(s.apply("allow", a.clone()), Err(Error::Io));
    s.disk.as_mut().unwrap().fail_sync = false;
    assert_eq!(s.apply("retry", a.clone()), Err(Error::Io));
    drop(s);
    let mut s = Session::open(dir.path(), binding).unwrap();
    assert_eq!(s.state(), &State::Unresolved("save".into()));
    let r = s.apply("allow", a).unwrap();
    assert!(!r.fresh && !r.permits_execution());
}

#[cfg(test)]
#[test]
fn replacement_after_publish_never_moves_memory_or_grants_execution() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let mut s = Session::open(
        dir.path(),
        Binding {
            session: "sync".into(),
            product: "demo".into(),
            workspace: "tmp".into(),
            model: "demo".into(),
        },
    )
    .unwrap();
    s.apply(
        "a",
        Begin {
            prompt: "report".into(),
        },
    )
    .unwrap();
    s.apply(
        "b",
        Assistant {
            text: String::new(),
            calls: vec!["save".into()],
        },
    )
    .unwrap();
    s.apply(
        "c",
        Propose {
            call: "save".into(),
            summary: "save".into(),
            version: "v1".into(),
            expires: 20,
        },
    )
    .unwrap();
    let decide = Decide {
        approve: true,
        proposal: 3,
        version: "v1".into(),
        now: 10,
    };
    s.disk.as_mut().unwrap().replace_after_publish = true;
    assert_eq!(s.apply("d", decide.clone()), Err(Error::Io));
    assert_eq!(s.state(), &State::Pending(3));
    assert!(s.since(3).unwrap().is_empty());
    assert_eq!(s.apply("d", decide), Err(Error::Io));
    assert_eq!(s.recover(), Err(Error::Io));
}

#[cfg(test)]
fn pending_save() -> (tempfile::TempDir, Binding, Session) {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let binding = Binding {
        session: "sync".into(),
        product: "demo".into(),
        workspace: "tmp".into(),
        model: "offline".into(),
    };
    let mut s = Session::open(dir.path(), binding.clone()).unwrap();
    s.apply(
        "start",
        Begin {
            prompt: "save".into(),
        },
    )
    .unwrap();
    s.apply(
        "reply",
        Assistant {
            text: String::new(),
            calls: vec!["save".into()],
        },
    )
    .unwrap();
    s.apply(
        "offer",
        Propose {
            call: "save".into(),
            summary: "save".into(),
            version: "one".into(),
            expires: 100,
        },
    )
    .unwrap();

    (dir, binding, s)
}

#[cfg(test)]
#[test]
fn retry_confirmation_after_failed_commit_checks_the_authoritative_log() {
    use std::fs;
    for after_rename in [false, true] {
        let (dir, binding, mut s) = pending_save();
        s.apply(
            "allow",
            Decide {
                proposal: 3,
                approve: true,
                version: "one".into(),
                now: 9,
            },
        )
        .unwrap();
        let proof = s.take_execution().unwrap().confirm(Disposition::Failed);
        s.recover().unwrap();
        let file = dir.path().join("sync.json");
        let hold = dir.path().join("hold");
        if after_rename {
            s.disk.as_mut().unwrap().fail_sync = true;
        } else {
            fs::rename(&file, &hold).unwrap();
        }
        assert_eq!(s.reconcile("late", &proof), Err(Error::Io));
        assert_eq!(s.state(), &State::Unresolved("save".into()));
        if !after_rename {
            fs::rename(hold, file).unwrap();
        }
        assert_eq!(s.reconcile("late", &proof), Err(Error::Io));
        drop(s);
        let snapshot = Session::inspect(dir.path(), &binding).unwrap().unwrap();
        assert_eq!(snapshot.find("late").is_some(), after_rename);
        let mut s = Session::open(dir.path(), binding).unwrap();
        let receipt = s.reconcile("late", &proof).unwrap();
        assert_eq!(receipt.fresh, !after_rename);
        assert!(!receipt.permits_execution());
        assert_eq!(s.state(), &State::Idle);
        assert_eq!(s.since(5).unwrap().len(), 1);
    }
}

#[cfg(test)]
mod identity_checks;
