//! In-memory prototype. No serialization, locking or persistent effects.
use super::*;
use Action::*;

pub struct Session {
    binding: Binding,
    log: Vec<Entry>,
    state: State,
    ids: HashSet<String>,
    queue: VecDeque<String>,
}
impl Session {
    pub fn memory(binding: Binding) -> Self {
        Self {
            binding,
            log: vec![],
            state: State::Idle,
            ids: HashSet::new(),
            queue: VecDeque::new(),
        }
    }
    pub fn binding(&self) -> &Binding {
        &self.binding
    }
    pub fn state(&self) -> &State {
        &self.state
    }
    pub fn since(&self, cursor: u64) -> std::result::Result<&[Entry], Error> {
        self.log.get(cursor as usize..).ok_or(Error::Invalid)
    }
    pub fn recover(&mut self) -> std::result::Result<(), Error> {
        if !matches!(self.state, State::Idle | State::Unresolved(_)) {
            self.apply(&uuid::Uuid::new_v4().to_string(), Interrupt)?;
        }
        Ok(())
    }
    pub fn apply(&mut self, op: &str, a: Action) -> std::result::Result<Receipt, Error> {
        if op.is_empty() {
            return Err(Error::Invalid);
        }
        if let Some(e) = self.log.iter().find(|e| e.op == op) {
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
        let sequence = self.log.len() as u64 + 1;
        let authorized = matches!(&a, Decide { approve: true, .. });
        let next = match (&self.state, &a) {
            (State::Idle, Begin { prompt }) if !prompt.trim().is_empty() => State::Running,
            (State::Running, Assistant { calls, .. }) if self.queue.is_empty() => {
                let mut ids = self.ids.clone();
                for id in calls {
                    if id.is_empty() || !ids.insert(id.clone()) {
                        return Err(Error::Conflict);
                    }
                }
                self.ids = ids;
                self.queue.extend(calls.iter().cloned());
                State::Running
            }
            (State::Running, Observe { call, .. }) if self.queue.front() == Some(call) => {
                self.queue.pop_front();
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
                    self.queue.pop_front();
                    State::Running
                } else if now >= expires {
                    return Err(Error::Expired);
                } else if version != expected {
                    return Err(Error::Stale);
                } else {
                    State::Executing(call.clone())
                }
            }
            (State::Executing(id), Result { call, .. }) if call == id => {
                self.queue.pop_front();
                State::Running
            }
            (State::Executing(id), Interrupt) => State::Unresolved(id.clone()),
            (State::Unresolved(_), Resolve { note }) if !note.trim().is_empty() => State::Idle,
            (State::Running | State::Pending(_), Finish { success, .. })
                if !success || self.queue.is_empty() =>
            {
                State::Idle
            }
            (State::Running | State::Pending(_), Interrupt) => State::Idle,
            _ => return Err(Error::State),
        };
        if next == State::Idle {
            self.queue.clear();
        }
        self.log.push(Entry {
            sequence,
            op: op.into(),
            action: a,
        });
        self.state = next;
        Ok(Receipt {
            sequence,
            fresh: true,
            authorized,
        })
    }
}
