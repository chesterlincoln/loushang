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
mod transition;
pub use settlement::{Confirmation, Execution};

// An old format may contain distinct full keys with the same protocol ID.
// Only the entry currently being replayed may use that compatibility rule.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Live,
    Replay,
}

fn valid_operation(op: &str) -> bool {
    (1..=256).contains(&op.len())
}

fn retry(entry: &Entry, action: &Action) -> std::result::Result<Receipt, Error> {
    if &entry.action != action {
        return Err(Error::Conflict);
    }
    Ok(Receipt {
        sequence: entry.sequence,
        fresh: false,
        authorized: false,
    })
}

pub struct Session {
    inputs: Option<inputs::Cache>,
    claimed: bool,
    custody: Option<custody::Tracking>,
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
            custody: None,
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
    /// Governed continuation histories require a verified selection (Version).
    /// May create an empty root or interrupt an existing active task. The
    /// host must know the intended source and serialize initialization.
    /// Never resume a missing branch as an empty root. An empty inspection
    /// alone is not proof that a name is free.
    ///
    /// Prefer [SessionDirectory::create] or [SessionDirectory::fork] for
    /// shared names. For recovery use [SessionDirectory::prepare_resume]
    /// and, with an input queue, [ResumeSelection::resume_at_inputs] with
    /// a trusted checkpoint. Never fall back here on failure. Preserve the
    /// originals and verify uncertain writes before taking further action.
    /// Replay validates every transition but never reissues authority.
    pub fn open(
        dir: impl AsRef<std::path::Path>,
        binding: Binding,
    ) -> std::result::Result<Self, Error> {
        let mut disk = storage::Storage::open(dir.as_ref(), &binding)?;
        let entries = disk.load(&binding)?;
        Self::attach(disk, binding, entries, None)
    }

    // An initial Begin belongs to this writer. Only reopening an existing
    // session through attach should interrupt a previously active turn.
    pub(super) fn initialize(
        binding: Binding,
        first: Option<(String, Action)>,
        publish: impl FnOnce(&Binding, &[Entry]) -> std::result::Result<storage::Storage, Error>,
    ) -> std::result::Result<Self, Error> {
        let mut session = Self::memory(binding);
        if let Some((op, action)) = first {
            session.apply(&op, action)?;
        }
        session.disk = Some(publish(&session.binding, &session.log)?);
        Ok(session)
    }

    pub(super) fn attach(
        disk: storage::Storage,
        binding: Binding,
        entries: Vec<Entry>,
        inputs: Option<inputs::Cache>,
    ) -> std::result::Result<Self, Error> {
        let mut s = Self::replay(binding, entries)?;
        if s.log
            .iter()
            .any(|entry| matches!(entry.action, Resolve { .. }))
        {
            return Err(Error::Version);
        }
        if inputs.is_none() && s.log.iter().any(|e| matches!(e.action, Input(_))) {
            return Err(Error::Stale);
        }
        s.disk = Some(disk);
        s.inputs = inputs;
        s.recover()?;
        Ok(s)
    }
    pub(super) fn snapshot(
        history: storage::History,
    ) -> std::result::Result<SessionSnapshot, Error> {
        let s = Self::replay(history.binding, history.entries)?;
        Ok(SessionSnapshot {
            managed_from: history.managed_from,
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
    /// Interrupt a live turn exactly once. An I/O error can precede or follow
    /// publication. Retain independent progress and reconcile before retrying.
    pub fn recover(&mut self) -> std::result::Result<(), Error> {
        self.verify_owner()?;
        if !matches!(self.state, State::Idle | State::Unresolved(_)) {
            self.append_generated(Interrupt)?;
        }
        Ok(())
    }
    /// Append an action from a trusted writer. Retrying the same operation and
    /// action returns the old position without authority. For governed calls,
    /// supply complete keys from [super::governance::call_key] in one batch.
    /// Reusing their protocol ID in this local session rejects the whole batch.
    pub fn apply(&mut self, op: &str, a: Action) -> std::result::Result<Receipt, Error> {
        if matches!(
            a,
            Input(_) | Rename { .. } | Settled { .. } | Resolve { .. }
        ) {
            self.verify_owner()?;
            return Err(Error::Denied);
        }
        self.append(op, a)
    }
    // An internal write is always new. Even an identical old receipt would
    // leave the current turn unchanged.
    fn append_generated(&mut self, action: Action) -> std::result::Result<u64, Error> {
        let op = crate::harness::identity::allocate()?.to_string();
        let receipt = self.append(&op, action)?;
        if !receipt.fresh {
            return Err(Error::Conflict);
        }
        Ok(receipt.sequence)
    }

    fn append(&mut self, op: &str, a: Action) -> std::result::Result<Receipt, Error> {
        if self.managed() && op.starts_with("resume/") {
            self.verify_owner()?;
            // An upgrade preserves only pre-existing local free-form keys.
            let (Some(first), Some(&index)) = (self.managed_from(), self.operations.get(op)) else {
                return Err(Error::Denied);
            };
            let entry = &self.log[index];
            if entry.sequence >= first {
                return Err(Error::Denied);
            }
            return retry(entry, &a);
        }
        if self.custody.is_some() {
            return self.tracked(op, a);
        }
        self.transition(op, a, Source::Live)
    }

    fn tracked(&mut self, op: &str, a: Action) -> std::result::Result<Receipt, Error> {
        let track = matches!(a, Interrupt | Note { .. });
        if matches!(a, Result { .. }) {
            return Err(Error::Denied);
        }
        let receipt = self.transition(op, a, Source::Live)?;
        if track
            && receipt.fresh
            && let Some(tracker) = &self.custody
        {
            tracker
                .advance(self)
                .inspect_err(|_| self.poisoned = true)?;
        }
        Ok(receipt)
    }

    pub(super) fn managed_from(&self) -> Option<u64> {
        self.disk.as_ref().and_then(|d| d.managed_from)
    }

    pub(super) fn managed(&self) -> bool {
        continuation::managed(self.ancestry(), self.managed_from())
    }

    // Called with the unique writer. Any error drops that writer.
    pub(super) fn continue_turn(
        &mut self,
        op: &str,
        begin: Action,
        expected: Option<&inputs::Checkpoint>,
    ) -> std::result::Result<Receipt, Error> {
        self.verify_owner()?;
        self.verify_queue_head(expected)?;
        let disk = self.disk.as_mut().ok_or(Error::State)?;
        disk.managed_from.get_or_insert(self.log.len() as u64 + 1);
        self.transition(op, begin, Source::Live)
    }

    pub(super) fn verify_queue_head(
        &mut self,
        expected: Option<&inputs::Checkpoint>,
    ) -> std::result::Result<(), Error> {
        if let Some(mark) = expected {
            if self.inputs()?.checkpoint() != *mark {
                return Err(Error::Stale);
            }
        } else {
            self.disk
                .as_ref()
                .ok_or(Error::State)?
                .require_absent_queue(&self.binding.session)?;
        }
        Ok(())
    }

    pub(super) fn track(&mut self, tracking: custody::Tracking) {
        self.custody = Some(tracking);
    }

    pub(super) fn custody_writer(&self, dir: &std::fs::File) -> std::result::Result<(), Error> {
        if self.recovery.is_some() {
            return Err(Error::State);
        }
        self.disk
            .as_ref()
            .ok_or(Error::State)?
            .verify_directory(dir)
    }

    pub(super) fn custody_head(&self) -> std::result::Result<HistoryCheckpoint, Error> {
        HistoryCheckpoint::capture(
            &self.binding,
            self.ancestry(),
            &self.log,
            self.managed_from(),
        )
    }

    pub(super) fn close_custody(
        &mut self,
        entry: custody::Close<'_>,
    ) -> std::result::Result<Receipt, Error> {
        let receipt = self.transition(entry.0, entry.1, Source::Live)?;
        self.custody = None;
        Ok(receipt)
    }

    fn transition(
        &mut self,
        op: &str,
        a: Action,
        source: Source,
    ) -> std::result::Result<Receipt, Error> {
        self.verify_owner()?;
        if let Some(receipt) = self.prior_receipt(op, &a)? {
            return Ok(receipt);
        }
        let sequence = self.log.len() as u64 + 1;
        let change = self.plan_change(&a, sequence, source)?;
        let authorized = matches!(&a, Decide { approve: true, .. });
        self.persist(Entry {
            sequence,
            op: op.into(),
            action: a,
        })?;
        self.operations.insert(op.into(), self.log.len() - 1);
        self.publish(change);
        if authorized {
            self.claimed = false;
        }
        Ok(Receipt {
            sequence,
            fresh: true,
            authorized,
        })
    }

    fn prior_receipt(&self, op: &str, a: &Action) -> std::result::Result<Option<Receipt>, Error> {
        if !valid_operation(op) {
            return Err(Error::Invalid);
        }
        if let Some(&index) = self.operations.get(op) {
            return retry(&self.log[index], a).map(Some);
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
        Ok(None)
    }

    fn persist(&mut self, entry: Entry) -> std::result::Result<(), Error> {
        self.log.push(entry);
        if let Some(disk) = &mut self.disk
            && let Err(e) = disk.save(&self.binding, &self.log, self.log.last().map(|e| &e.action))
        {
            self.log.pop();
            self.full = e == Error::Capacity;
            self.poisoned = e != Error::Capacity;
            return Err(e);
        }
        Ok(())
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
fn empty_save() -> (tempfile::TempDir, Binding, Session) {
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
    let s = Session::open(dir.path(), binding.clone()).unwrap();
    (dir, binding, s)
}

#[cfg(test)]
#[test]
fn failed_continuation_sync_leaves_a_complete_but_unconfirmed_record() {
    let (dir, binding, mut writer) = empty_save();
    writer.disk.as_mut().unwrap().fail_sync = true;
    let outcome = writer.continue_turn(
        "resume/1/new/5/6/scope",
        Begin {
            prompt: "one".into(),
        },
        None,
    );
    assert_eq!(outcome, Err(Error::Io));
    assert!(writer.since(0).unwrap().is_empty());
    assert_eq!(writer.recover(), Err(Error::Io));
    drop(writer);
    let view = Session::inspect(dir.path(), &binding).unwrap().unwrap();
    assert_eq!(view.revision(), 1);
    assert_eq!(view.managed_from, Some(1));
    assert_eq!(view.state(), &State::Running);
}

#[cfg(test)]
fn pending_save() -> (tempfile::TempDir, Binding, Session) {
    let (dir, binding, mut s) = empty_save();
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

#[cfg(test)]
#[test]
fn loss_of_directory_access_after_planning_permanently_closes_the_writer() {
    use std::fs::{Permissions, set_permissions};
    use std::os::unix::fs::PermissionsExt;

    let (dir, binding, mut session) = pending_save();
    let action = Decide {
        proposal: 3,
        approve: true,
        version: "one".into(),
        now: 9,
    };
    session.verify_owner().unwrap();
    session.plan_change(&action, 4, Source::Live).unwrap();
    // Force failure inside persist, after the entry check but before publication.
    set_permissions(dir.path(), Permissions::from_mode(0o500)).unwrap();
    let result = session.persist(Entry {
        sequence: 4,
        op: "approve".into(),
        action: action.clone(),
    });
    set_permissions(dir.path(), Permissions::from_mode(0o700)).unwrap();
    assert_eq!(result, Err(Error::Io));
    assert_eq!(session.state(), &State::Pending(3));
    assert!(session.since(3).unwrap().is_empty());
    assert_eq!(session.apply("approve", action), Err(Error::Io));
    drop(session);
    let reopened = Session::open(dir.path(), binding).unwrap();
    assert_eq!(reopened.state(), &State::Idle);
    assert!(matches!(
        reopened.since(3).unwrap(),
        [Entry {
            action: Interrupt,
            ..
        }]
    ));
}
