//! Adapt a trusted session to the sole Agent loop. No model or tool retries here.
use super::{
    Action, Entry, State,
    governance::{Run, call_key},
};
use crate::{
    agent::{self, Failure},
    ai::{self, Message},
};
use std::collections::VecDeque;

pub enum Start {
    Replayed(u64),
    Finished(agent::Report),
}
#[derive(Clone)]
pub struct Turn {
    pub model: ai::Model,
    pub options: ai::CallOptions,
    pub limits: agent::Limits,
    pub include_history: bool,
}
impl Turn {
    pub fn new(model: ai::Model) -> Self {
        Self {
            model,
            options: Default::default(),
            limits: Default::default(),
            include_history: false,
        }
    }
}

impl Run<'_> {
    /// Wait to completion, including the cleanup of a cancelled tool.
    pub async fn start(&mut self, op: &str, prompt: &str, turn: Turn) -> Result<Start, Failure> {
        if self.session.binding().model != turn.model.id().to_string()
            || op.trim().is_empty()
            || op.len() > 128
            || prompt.trim().is_empty()
            || prompt.len() > 16384
            || !(1..=3600).contains(&self.approval_timeout.as_secs())
            || self.approval_timeout.subsec_nanos() != 0
        {
            return Err(Failure::Policy);
        }
        let receipt = self
            .session
            .apply(
                &format!("user/{op}"),
                Action::Begin {
                    prompt: prompt.into(),
                },
            )
            .map_err(|e| match e {
                super::Error::Conflict => Failure::Duplicate,
                super::Error::State => Failure::Policy,
                _ => Failure::Storage,
            })?;
        if !receipt.fresh {
            return Ok(Start::Replayed(receipt.sequence));
        }
        let log = self.session.since(0).map_err(|_| Failure::Storage)?;
        self.ui.committed(log.last().ok_or(Failure::Storage)?);
        let mut messages = if turn.include_history {
            history(log)
        } else {
            vec![]
        };
        messages.push(Message::User(prompt.into()));
        let context = ai::Context {
            system: Some(self.product.instructions()),
            tools: self.product.tools(),
            messages,
        };
        let revision = self.product.revision();
        let limits = turn.limits;
        let token = turn.options.cancellation.clone();
        let mut host = Driver {
            run: self,
            turn,
            context,
            revision,
        };
        let report = agent::run(&mut host, limits, token).await;
        if matches!(self.session.state(), State::Running | State::Pending(_)) {
            self.append(Action::Finish {
                success: report.exit == agent::Exit::Complete,
                reason: format!("{:?}", report.exit),
            })?;
        }
        Ok(Start::Finished(report))
    }
}

fn history(log: &[Entry]) -> Vec<Message> {
    // Retain at most four completed conversations. Exclude reasoning, observations
    // and unmatched batches. Policy to resend these excerpts is explicit.
    let mut pairs = VecDeque::new();
    let mut user = None;
    let mut text = None;
    for entry in log {
        match &entry.action {
            Action::Begin { prompt } => {
                user = Some(prompt);
                text = None;
            }
            Action::Assistant {
                text: answer,
                calls,
            } if calls.is_empty() => text = Some(answer),
            Action::Finish { success: true, .. } => {
                if let (Some(prompt), Some(answer)) = (user.take(), text.take())
                    && !answer.is_empty()
                {
                    pairs.push_back((prompt, answer));
                    if pairs.len() > 4 {
                        pairs.pop_front();
                    }
                }
            }
            _ => {}
        }
    }
    let mut messages = vec![];
    for (prompt, answer) in pairs {
        messages.push(Message::User(prompt.clone()));
        messages.push(Message::AssistantText(answer.chars().take(4096).collect()));
    }
    messages
}

struct Driver<'a, 's> {
    run: &'a mut Run<'s>,
    turn: Turn,
    context: ai::Context,
    revision: String,
}
impl Driver<'_, '_> {
    fn validate(&self) -> Result<(), Failure> {
        if self.revision.is_empty()
            || self.run.product.revision() != self.revision
            || self.run.product.tools() != self.context.tools
        {
            return Err(Failure::Policy);
        }
        Ok(())
    }
}
#[async_trait::async_trait]
impl agent::Host for Driver<'_, '_> {
    async fn prepare(&mut self, _: u16) -> Result<agent::Sample, Failure> {
        self.validate()?;
        let o = &self.turn.options;
        let options = ai::CallOptions {
            timeout: o.timeout,
            idle_timeout: o.idle_timeout,
            max_attempts: o.max_attempts,
            generation: o.generation.clone(),
            recorder: o.recorder.clone(),
            trace: o.trace.clone(),
            adapter: o.adapter.clone(),
            ..Default::default()
        };
        Ok(agent::Sample {
            model: self.turn.model.clone(),
            context: self.context.clone(),
            options,
        })
    }
    fn display(&mut self, e: ai::Event) {
        if let ai::Event::Text(text) = e {
            self.run.ui.text(&text)
        }
    }
    async fn commit(&mut self, reply: &ai::Reply) -> Result<(), Failure> {
        self.validate()?;
        let calls: Vec<_> = reply
            .calls
            .iter()
            .map(|c| call_key(self.run.product, c).ok_or(Failure::Policy))
            .collect::<Result<_, _>>()?;
        let log = self.run.session.since(0).map_err(|_| Failure::Storage)?;
        for e in log {
            if let Action::Assistant { calls: old, .. } = &e.action
                && old.iter().any(|id| {
                    calls
                        .iter()
                        .any(|key| id.split('.').next() == key.split('.').next())
                })
            {
                return Err(Failure::Duplicate);
            }
        }
        self.run.append(Action::Assistant {
            text: reply.text.clone(),
            calls,
        })?;
        self.context.messages.push(reply.clone().into());
        Ok(())
    }
    async fn execute(
        &mut self,
        c: &ai::ToolCall,
        token: &ai::Cancellation,
    ) -> Result<agent::Control, Failure> {
        self.validate()?;
        let out = self.run.handle(c, token).await?;
        self.context.messages.push(Message::Tool {
            id: c.id.clone(),
            content: out.content,
            failed: out.failed,
        });
        Ok(agent::Control::Continue)
    }
}

#[cfg(test)]
mod excerpt_tests {
    use super::*;

    #[test]
    fn limit_history_to_four_successes_and_truncate_by_unicode_scalar() {
        let mut log = Vec::new();
        for turn in 0..6 {
            for action in [
                Action::Begin {
                    prompt: format!("question {turn}"),
                },
                Action::Assistant {
                    text: format!("{}tail", "答".repeat(4096)),
                    calls: vec![],
                },
                Action::Finish {
                    success: turn != 3,
                    reason: "done".into(),
                },
            ] {
                let sequence = log.len() as u64 + 1;
                log.push(Entry {
                    sequence,
                    op: sequence.to_string(),
                    action,
                });
            }
        }
        let expected: Vec<_> = [1, 2, 4, 5]
            .into_iter()
            .flat_map(|turn| {
                [
                    Message::User(format!("question {turn}")),
                    Message::AssistantText("答".repeat(4096)),
                ]
            })
            .collect();
        assert_eq!(history(&log), expected);
        let expected_revision = log.len() as u64;
        log.push(Entry {
            sequence: expected_revision + 1,
            op: "metadata".into(),
            action: Action::Rename {
                expected: expected_revision,
                name: "private title".into(),
            },
        });
        assert_eq!(history(&log), expected);
    }
}
