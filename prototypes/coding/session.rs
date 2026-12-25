//! One session, one file, injected faults. IDs are local to this session.
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Decision {
    Allow,
    Reject,
}
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Resolution {
    Observed,
    Abandoned,
}
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Outcome {
    Denied,
    Edited,
    Passed,
    Failed,
    Stale,
    Unknown,
}
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Error {
    Busy,
    Conflict,
    NoRequest,
    Unresolved,
    NoProposal,
}
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum Action {
    Replace(String),
    Run(&'static str),
}
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Request {
    pub id: u64,
    pub action: Action,
    pub before: String,
}

#[derive(Default)]
pub struct Session {
    source: String,
    serial: u64,
    pending: Option<Request>,
    decisions: BTreeMap<u64, (Decision, Outcome)>,
    resolutions: BTreeMap<u64, Resolution>,
    lose_receipt: bool,
}

impl Session {
    pub fn new(source: &str) -> Self {
        Self {
            source: source.into(),
            ..Self::default()
        }
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn history(&self) -> Vec<Outcome> {
        self.decisions.values().map(|(_, result)| *result).collect()
    }

    pub fn reopen(self) -> Self {
        Self {
            pending: None,
            ..self
        }
    }

    pub fn repair(&mut self, prompt: &str) -> Result<Request, Error> {
        // Deterministic model double, deliberately limited to the synthetic fixture.
        if prompt != "修复加法" || self.source != "return a - b" {
            return Err(Error::NoProposal);
        }
        self.propose(Action::Replace("return a + b".into()))
    }

    pub fn verify(&mut self) -> Result<Request, Error> {
        self.propose(Action::Run("check-addition"))
    }

    pub fn unresolved(&self) -> Option<u64> {
        self.decisions.iter().find_map(|(&id, &(_, result))| {
            (result == Outcome::Unknown && !self.resolutions.contains_key(&id)).then_some(id)
        })
    }

    /// Append an operator judgement. It cannot rewrite the result or trigger execution.
    pub fn resolve(&mut self, id: u64, resolution: Resolution) -> Result<(), Error> {
        if let Some(previous) = self.resolutions.get(&id) {
            return if *previous == resolution {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        if self.unresolved() != Some(id) {
            return Err(Error::NoRequest);
        }
        self.resolutions.insert(id, resolution);
        Ok(())
    }

    pub fn resolution(&self, id: u64) -> Option<Resolution> {
        self.resolutions.get(&id).copied()
    }

    fn propose(&mut self, action: Action) -> Result<Request, Error> {
        if self.pending.is_some() {
            return Err(Error::Busy);
        }
        if self.unresolved().is_some() {
            return Err(Error::Unresolved);
        }
        self.serial += 1;
        let request = Request {
            id: self.serial,
            action,
            before: self.source.clone(),
        };
        self.pending = Some(request.clone());
        Ok(request)
    }

    pub fn decide(&mut self, id: u64, decision: Decision) -> Result<Outcome, Error> {
        if let Some(&(prior, outcome)) = self.decisions.get(&id) {
            return if decision == prior {
                Ok(outcome)
            } else {
                Err(Error::Conflict)
            };
        }
        let request = self
            .pending
            .take_if(|p| p.id == id)
            .ok_or(Error::NoRequest)?;
        let result = if decision == Decision::Reject {
            Outcome::Denied
        } else if request.before != self.source {
            Outcome::Stale
        } else {
            self.decisions.insert(id, (decision, Outcome::Unknown));
            let result = match request.action {
                Action::Replace(text) => {
                    self.source = text;
                    Outcome::Edited
                }
                Action::Run(_) if self.source == "return a + b" => Outcome::Passed,
                Action::Run(_) => Outcome::Failed,
            };
            if std::mem::take(&mut self.lose_receipt) {
                return Ok(Outcome::Unknown);
            }
            result
        };
        self.decisions.insert(id, (decision, result));
        Ok(result)
    }

    #[cfg(test)]
    pub fn external_edit(&mut self, text: &str) {
        self.source = text.into();
    }

    pub fn lose_next_receipt(&mut self) {
        self.lose_receipt = true;
    }
}
