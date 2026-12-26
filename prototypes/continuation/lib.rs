//! Single writer. IDs and fingerprints stand for validated canonical identities.
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct WorkId(pub u64);

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub struct Scope {
    pub product: u32,
    pub workspace: u32,
    pub session: u32,
    pub branch: u32,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Input {
    pub scope: Scope,
    pub actor: u32,
    pub id: u32,
    pub parent: u32,
    pub goal: u32,
    pub work_id: WorkId,
    pub binding: u32,
    pub content: &'static str,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Writer(u64, Scope, u32);

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Error {
    Denied,
    Conflict,
    Stale,
    Busy,
    Unknown,
    Invalid,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Proposal {
    pub scope: Scope,
    pub input: u32,
    pub call: u32,
    pub fingerprint: u32,
    pub expires: u64,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Phase {
    Ready,
    Waiting(Proposal),
    Intent(Proposal),
    Stopping(Proposal),
    Unknown(Proposal),
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Outcome {
    Completed,
    Failed,
    NotStarted,
    Disposed,
}

pub struct Session {
    scope: Scope,
    owner: Option<Writer>,
    committed: BTreeMap<u32, Input>,
    head: u32,
    seen: BTreeMap<u32, Proposal>,
    results: BTreeMap<u32, Outcome>,
    phase: Phase,
    complete: bool,
}
impl Session {
    pub fn open(scope: Scope) -> Self {
        Self {
            scope,
            owner: None,
            committed: BTreeMap::new(),
            head: 0,
            seen: BTreeMap::new(),
            results: BTreeMap::new(),
            phase: Phase::Ready,
            complete: true,
        }
    }
    /// False means phase and results are historical previews only.
    pub fn history_complete(&self) -> bool {
        self.complete
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn head(&self) -> u32 {
        self.head
    }
    pub fn result(&self, call: u32) -> Option<Outcome> {
        self.results.get(&call).copied()
    }
    pub fn revoke(&mut self) {
        self.owner = None;
        if matches!(self.phase, Phase::Waiting(_)) {
            self.phase = Phase::Ready;
        }
    }
    pub fn recover(&mut self) {
        self.revoke();
        if let Phase::Intent(p) | Phase::Stopping(p) = self.phase {
            self.phase = Phase::Unknown(p);
        }
    }
    /// Incomplete reads can only serve previews. A full cold read is required.
    pub fn incomplete_read(&mut self) {
        self.recover();
        self.complete = false;
    }
    pub fn attach(&mut self, actor: u32) -> Result<Writer, Error> {
        if !self.complete {
            return Err(Error::Unknown);
        }
        self.revoke();
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let epoch = NEXT
            .try_update(Relaxed, Relaxed, |n| n.checked_add(1))
            .map_err(|_| Error::Denied)?;
        let writer = Writer(epoch, self.scope, actor);
        self.owner = Some(writer);
        Ok(writer)
    }
    fn check(&self, w: Writer) -> Result<(), Error> {
        if self.owner == Some(w) {
            Ok(())
        } else {
            Err(Error::Denied)
        }
    }
    pub fn submit(&mut self, w: Writer, i: Input) -> Result<bool, Error> {
        self.check(w)?;
        if i.actor != w.2 || i.scope != self.scope {
            return Err(Error::Denied);
        }
        if i.id == 0 || i.content.trim().is_empty() {
            return Err(Error::Invalid);
        }
        if let Some(old) = self.committed.get(&i.id) {
            return if *old == i {
                Ok(false)
            } else {
                Err(Error::Conflict)
            };
        }
        if self.phase != Phase::Ready {
            return Err(Error::Busy);
        }
        if self.head != i.parent {
            return Err(Error::Stale);
        }
        self.committed.insert(i.id, i);
        self.head = i.id;
        Ok(true)
    }
    pub fn propose(&mut self, w: Writer, p: Proposal) -> Result<(), Error> {
        self.check(w)?;
        if self.phase != Phase::Ready {
            return Err(Error::Busy);
        }
        if p.input == 0 || p.input != self.head || p.scope != self.scope || p.call == 0 {
            return Err(Error::Stale);
        }
        if self.seen.contains_key(&p.call) {
            return Err(Error::Conflict);
        }
        self.seen.insert(p.call, p);
        self.phase = Phase::Waiting(p);
        Ok(())
    }
    pub fn decide(
        &mut self,
        w: Writer,
        p: Proposal,
        allow: bool,
        current: u32,
        now: u64,
    ) -> Result<(), Error> {
        self.check(w)?;
        if self.phase != Phase::Waiting(p) {
            return Err(Error::Stale);
        }
        self.phase = Phase::Ready;
        if !allow {
            return Ok(());
        }
        if p.fingerprint != current || now >= p.expires {
            return Err(Error::Stale);
        }
        self.phase = Phase::Intent(p);
        Ok(())
    }
    pub fn cancel(&mut self, w: Writer, p: Proposal) -> Result<(), Error> {
        self.check(w)?;
        self.phase = match self.phase {
            Phase::Waiting(x) if p == x => Phase::Ready,
            Phase::Intent(x) | Phase::Stopping(x) if p == x => Phase::Stopping(p),
            _ => return Err(Error::Stale),
        };
        Ok(())
    }
    /// The original execution owner supplies either a confirmed disposition or no evidence.
    pub fn settle(&mut self, p: Proposal, evidence: Option<Outcome>) -> Result<(), Error> {
        if !self.complete {
            return Err(Error::Unknown);
        }
        match self.phase {
            Phase::Intent(x) | Phase::Stopping(x) | Phase::Unknown(x) if x == p => {}
            _ => return Err(Error::Stale),
        }
        let Some(outcome) = evidence else {
            self.phase = Phase::Unknown(p);
            return Err(Error::Unknown);
        };
        self.results.insert(p.call, outcome);
        self.phase = Phase::Ready;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Work {
    pub product: u32,
    pub workspace: u32,
    pub goal: u32,
    pub work_id: WorkId,
    pub method: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Source(pub Scope, pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Changed,
    Checked(Source, bool),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fact {
    pub work: Work,
    pub actor: u32,
    pub artifact: u32,
    pub action: Action,
}
pub type Sources = BTreeMap<Source, Fact>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Open,
    Changed,
    Failed,
    Verified,
    Stale,
    Unknown,
}

/// Ordered references accepted by the work writer. Source reads are done afresh.
pub struct Record {
    work: Work,
    refs: Vec<(Source, Fact)>,
}
impl Record {
    pub fn new(work: Work) -> Self {
        Self { work, refs: vec![] }
    }
    pub fn accept(&mut self, r: Source, facts: &Sources) -> Result<bool, Error> {
        let f = *facts.get(&r).ok_or(Error::Unknown)?;
        if r.0.product != self.work.product
            || r.0.workspace != self.work.workspace
            || f.work != self.work
            || r.1 == 0
        {
            return Err(Error::Denied);
        }
        if let Some((_, old)) = self.refs.iter().find(|(key, _)| *key == r) {
            return if *old == f {
                Ok(false)
            } else {
                Err(Error::Conflict)
            };
        }
        if self
            .refs
            .iter()
            .any(|(key, _)| key.0 == r.0 && key.1 >= r.1)
        {
            return Err(Error::Stale);
        }
        if let Action::Checked(for_change, _) = f.action {
            let (reference, change) = self
                .refs
                .iter()
                .rev()
                .find(|(_, fact)| fact.action == Action::Changed)
                .ok_or(Error::Stale)?;
            if *reference != for_change || change.artifact != f.artifact {
                return Err(Error::Stale);
            }
            if self
                .refs
                .iter()
                .any(|(_, prior)| prior.action == Action::Changed && prior.actor == f.actor)
            {
                return Err(Error::Denied);
            }
        }
        self.refs.push((r, f));
        Ok(true)
    }
    pub fn assess(&self, facts: &Sources, current: Option<u32>) -> Status {
        let Some((_, last)) = self.refs.last() else {
            return Status::Open;
        };
        if current.is_none() || self.refs.iter().any(|(r, f)| facts.get(r) != Some(f)) {
            return Status::Unknown;
        }
        if current != Some(last.artifact) {
            return Status::Stale;
        }
        match last.action {
            Action::Changed => Status::Changed,
            Action::Checked(_, false) => Status::Failed,
            Action::Checked(_, true) => Status::Verified,
        }
    }
}
