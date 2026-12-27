//! Plan a single entry without publishing its calls or changing the visible state.
//! Observing an expired approval is sticky even when no entry can be admitted.
use super::{Action, Action::*, Error, Session, Source, State, naming};

pub(super) struct Change {
    next: State,
    calls: Calls,
}

enum Calls {
    Keep,
    Accept(Vec<String>),
    Consume,
}

impl Change {
    fn enter(next: State) -> Self {
        Self {
            next,
            calls: Calls::Keep,
        }
    }
    fn consume() -> Self {
        Self {
            next: State::Running,
            calls: Calls::Consume,
        }
    }
}

impl Session {
    pub(super) fn plan_change(
        &mut self,
        action: &Action,
        sequence: u64,
        source: Source,
    ) -> std::result::Result<Change, Error> {
        match &self.state {
            State::Idle => idle(action, sequence),
            State::Running => self.running(action, sequence, source),
            State::Pending(n) => self.pending(action, *n),
            State::Executing(id) => executing(id, action),
            State::Unresolved(id) => self.unresolved(id, action, source),
        }
    }

    fn running(
        &self,
        action: &Action,
        sequence: u64,
        source: Source,
    ) -> std::result::Result<Change, Error> {
        match action {
            Input(commit) if self.allows_input(commit) => Ok(Change::enter(State::Running)),
            Assistant { calls, .. } if self.queue.is_empty() => {
                self.validate_calls(calls, source)?;
                Ok(Change {
                    next: State::Running,
                    calls: Calls::Accept(calls.clone()),
                })
            }
            Observe { call, .. } if self.queue.front() == Some(call) => Ok(Change::consume()),
            Propose {
                call,
                summary,
                version,
                expires,
            } if self.queue.front() == Some(call) => proposal(sequence, summary, version, *expires),
            _ => self.finish(action),
        }
    }

    fn finish(&self, action: &Action) -> std::result::Result<Change, Error> {
        match action {
            Finish { success, .. } if !success || self.queue.is_empty() => {
                Ok(Change::enter(State::Idle))
            }
            Interrupt => Ok(Change::enter(State::Idle)),
            _ => Err(Error::State),
        }
    }

    fn pending(&mut self, action: &Action, current: u64) -> std::result::Result<Change, Error> {
        let Decide {
            proposal,
            approve,
            version,
            now,
        } = action
        else {
            return self.finish(action);
        };
        if current != *proposal {
            return Err(Error::State);
        }
        let Propose {
            call,
            version: expected,
            expires,
            ..
        } = &self.log[(current - 1) as usize].action
        else {
            return Err(Error::State);
        };
        if !approve {
            return Ok(Change::consume());
        }
        if now >= expires {
            self.expired = Some(current);
            return Err(Error::Expired);
        }
        if version != expected {
            return Err(Error::Stale);
        }
        if self.expired == Some(current) {
            return Err(Error::Expired);
        }
        Ok(Change::enter(State::Executing(call.clone())))
    }

    fn unresolved(
        &self,
        id: &str,
        action: &Action,
        source: Source,
    ) -> std::result::Result<Change, Error> {
        match action {
            Resolve { note } if source == Source::Replay && !note.trim().is_empty() => {
                Ok(Change::enter(State::Idle))
            }
            Note { note } => self.annotate(id, note),
            Settled { call, decision, .. } if id == call => self.settle(*decision),
            _ => Err(Error::State),
        }
    }
    fn annotate(&self, id: &str, note: &str) -> std::result::Result<Change, Error> {
        if note.trim().is_empty() || note.len() > 512 {
            return Err(Error::Invalid);
        }
        if !matches!(self.log.last().map(|e| &e.action), Some(Interrupt)) {
            return Err(Error::State);
        }
        Ok(Change::enter(State::Unresolved(id.into())))
    }
    fn settle(&self, decision: u64) -> std::result::Result<Change, Error> {
        // Only an interruption and at most one note can follow this decision.
        let original = self
            .log
            .iter()
            .rev()
            .find(|e| !matches!(e.action, Note { .. } | Interrupt));
        if !original.is_some_and(|e| {
            e.sequence == decision && matches!(e.action, Decide { approve: true, .. })
        }) {
            return Err(Error::State);
        }
        Ok(Change::enter(State::Idle))
    }
    pub(super) fn publish(&mut self, change: Change) {
        match change.calls {
            Calls::Keep => {}
            Calls::Accept(batch) => {
                self.ids.extend(batch.iter().cloned());
                self.queue.extend(batch);
            }
            Calls::Consume => {
                self.queue.pop_front();
            }
        }
        if change.next == State::Idle {
            self.queue.clear();
        }
        self.state = change.next;
    }
}

fn idle(action: &Action, sequence: u64) -> std::result::Result<Change, Error> {
    match action {
        Rename { expected, name } => {
            if *expected != sequence - 1 {
                return Err(Error::Stale);
            }
            if !naming::valid(name) {
                return Err(Error::Invalid);
            }
            Ok(Change::enter(State::Idle))
        }
        Begin { prompt } if !prompt.trim().is_empty() => Ok(Change::enter(State::Running)),
        _ => Err(Error::State),
    }
}
fn proposal(
    sequence: u64,
    summary: &str,
    version: &str,
    expires: u64,
) -> std::result::Result<Change, Error> {
    if version.is_empty() || summary.trim().is_empty() || expires == 0 {
        return Err(Error::State);
    }
    Ok(Change::enter(State::Pending(sequence)))
}
fn executing(id: &str, action: &Action) -> std::result::Result<Change, Error> {
    match action {
        Result { call, .. } if call == id => Ok(Change::consume()),
        Interrupt => Ok(Change::enter(State::Unresolved(id.into()))),
        _ => Err(Error::State),
    }
}
