//! Adapt a trusted session to the sole Agent loop. No model or tool retries here.
use super::{
    Action, Entry, ReplyAnchor, State,
    governance::{Run, call_key, new_operation, valid_timeout},
    inputs::Delivery,
};
use crate::{
    agent::{self, Failure},
    ai::{self, Message},
};
use std::{collections::VecDeque, sync::Arc};

pub enum Start {
    Replayed(u64),
    Finished(agent::Report),
}
#[derive(Clone)]
pub struct Turn {
    pub model: ai::Model,
    /// Session runs require Pairing::Strict, including for replay. A request
    /// to repair messages is rejected with Failure::Policy before admission.
    pub options: ai::CallOptions,
    pub limits: agent::Limits,
    /// Off by default. Include up to four eligible successful exchanges on
    /// this source. A new assistant message supersedes the previous answer,
    /// even when it requests a tool. Skipping an exchange can bring an
    /// older one into the window. Only opt in if the current recipient and
    /// the resulting selection are authorized. A model ID alone is insufficient.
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

/// Main request or tool continuation. Positions are local to the original
/// session source. The host must bind its own authority and storage identity.
#[non_exhaustive]
pub struct Sampling<'a> {
    /// Retain with the trusted attempt intent. This does not imply a send.
    /// The same key covers every provider retry in this logical call.
    pub reply_anchor: ReplyAnchor,
    pub binding: &'a super::Binding,
    /// Sequence of this task's committed Begin.
    pub begin: u64,
    /// Latest committed sequence after any tool batch.
    pub head: u64,
    /// One-based Agent round in this task. Provider retries share a round.
    pub round: u16,
    pub product_revision: &'a str,
    /// Compare the full binding, not only the catalog ID.
    pub model: &'a ai::Model,
}

/// Trusted per-sample policy. See the sampling example for offline usage.
pub trait Recording: Send {
    /// Check authority and provide the recorder for all attempts of one
    /// logical call. Stay bounded, synchronous and free of external effects.
    /// Reject with Failure::Policy or Failure::Storage. Commit in the recorder.
    /// A successful bind may be followed by cancellation or preflight failure
    /// without any record. The reported turn count is not a count of binds.
    fn bind(&mut self, site: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure>;

    /// Authorize a fresh user request admitted after a reply without tools.
    /// The earlier tool policy does not apply. Deny by default even when a
    /// previous round had permission. The same per-attempt rules as bind apply.
    fn bind_after_reply(&mut self, _site: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure> {
        Err(Failure::Policy)
    }
}

fn admission_failure(error: super::Error) -> Failure {
    match error {
        super::Error::Conflict => Failure::Duplicate,
        super::Error::State => Failure::Policy,
        _ => Failure::Storage,
    }
}

impl Run<'_> {
    /// Requires strict tool pairing, as in [Run::start].
    /// Use a fresh recording decision at each sampling boundary. Reject a
    /// second policy in turn.options.recorder before admission, even for replay.
    /// Replays never sample. Inspect the finished report for bind or recording
    /// failures. Admission and finalization errors are returned directly.
    /// Cancel via the turn token and await cleanup. As with start, schedule
    /// this on a worker suitable for synchronous session storage access.
    pub async fn start_recorded(
        &mut self,
        op: &str,
        prompt: &str,
        turn: Turn,
        recording: &mut dyn Recording,
    ) -> Result<Start, Failure> {
        if turn.options.recorder.is_some() {
            return Err(Failure::Policy);
        }
        self.start_inner(op, prompt, turn, Some(recording)).await
    }

    /// Reject non-strict tool pairing with [Failure::Policy] before writing
    /// or replaying. Check existing activity before retrying an operation.
    /// Wait to completion, including the cleanup of a cancelled tool.
    /// Each sample checks the original writer synchronously. Use a dedicated
    /// worker. Per-attempt permission still belongs to the trusted recorder.
    pub async fn start(&mut self, op: &str, prompt: &str, turn: Turn) -> Result<Start, Failure> {
        self.start_inner(op, prompt, turn, None).await
    }

    pub(super) fn validate_turn(&self, turn: &Turn) -> Result<(), Failure> {
        if self.session.managed()
            || turn.options.pairing != ai::Pairing::Strict
            || self.session.binding().model != turn.model.id().to_string()
            || !valid_timeout(self.approval_timeout)
        {
            return Err(Failure::Policy);
        }
        Ok(())
    }

    fn admit(&mut self, op: &str, prompt: &str, turn: &Turn) -> Result<super::Receipt, Failure> {
        self.validate_turn(turn)?;
        let (key, action) = super::first::begin(op, prompt).map_err(|_| Failure::Policy)?;
        self.ui.verify()?;
        self.session.apply(&key, action).map_err(admission_failure)
    }

    async fn start_inner(
        &mut self,
        op: &str,
        prompt: &str,
        turn: Turn,
        recording: Option<&mut dyn Recording>,
    ) -> Result<Start, Failure> {
        let receipt = self.admit(op, prompt, &turn)?;
        if !receipt.fresh {
            self.ui.verify()?;
            return Ok(Start::Replayed(receipt.sequence));
        }
        self.publish(receipt.sequence)?;
        self.drive(receipt.sequence, prompt, turn, recording, None)
            .await
            .map(Start::Finished)
    }

    pub(super) async fn drive(
        &mut self,
        begin: u64,
        prompt: &str,
        turn: Turn,
        recording: Option<&mut dyn Recording>,
        delivery: Option<Delivery<'_>>,
    ) -> Result<agent::Report, Failure> {
        let context = self.context(prompt, turn.include_history)?;
        let revision = self.product.revision();
        let limits = turn.limits;
        let token = turn.options.cancellation.clone();
        let mut host = Driver {
            recording: recording.map(|policy| Recorded {
                policy,
                pending: None,
                after_reply: false,
            }),
            begin,
            delivery,
            run: self,
            turn,
            context,
            revision,
            sampling: token.child_token(),
        };
        let report = agent::run(&mut host, limits, token).await;
        // A queued host must reconcile uncertain writes before any further
        // action, including termination. Preserve legacy report handling.
        if host.delivery.is_some() && report.exit == agent::Exit::Failed(Failure::Storage) {
            return Err(Failure::Storage);
        }
        if matches!(self.session.state(), State::Running | State::Pending(_)) {
            self.append(Action::Finish {
                success: report.exit == agent::Exit::Complete,
                reason: format!("{:?}", report.exit),
            })?;
        }
        Ok(report)
    }

    fn context(&self, prompt: &str, include_history: bool) -> Result<ai::Context, Failure> {
        let mut messages = if include_history {
            history(self.session.since(0).map_err(|_| Failure::Storage)?)
        } else {
            vec![]
        };
        messages.push(Message::User(prompt.into()));
        Ok(ai::Context {
            system: Some(self.product.instructions()),
            tools: self.product.tools(),
            messages,
        })
    }
}

fn history(log: &[Entry]) -> Vec<Message> {
    // Retain at most four completed conversations. Exclude reasoning, observations
    // and unmatched batches. Policy to resend these excerpts is explicit.
    let mut pairs = VecDeque::new();
    for pair in excerpts(log) {
        if pairs.len() == 4 {
            pairs.pop_front();
        }
        pairs.push_back(pair);
    }
    let mut messages = vec![];
    for (prompt, answer) in pairs {
        messages.push(Message::User(prompt.to_owned()));
        messages.push(Message::AssistantText(answer.chars().take(4096).collect()));
    }
    messages
}

// The session has already validated the action order. Handle every action
// explicitly so a new kind of input cannot silently inherit the old question.
fn excerpts(log: &[Entry]) -> impl Iterator<Item = (&str, &str)> {
    let mut question = None;
    let mut answer = None;
    log.iter().filter_map(move |entry| {
        match &entry.action {
            Action::Input(_) => {
                question = None;
                answer = None;
            }
            Action::Begin { prompt } => {
                question = Some(prompt.as_str());
                answer = None;
            }
            Action::Assistant { text, calls } => {
                answer = (calls.is_empty() && !text.is_empty()).then_some(text.as_str());
            }
            Action::Finish { success, .. } => {
                let pair = question.take().zip(answer.take());
                return pair.filter(|_| *success);
            }
            Action::Interrupt => {
                question = None;
                answer = None;
            }
            Action::Observe { .. }
            | Action::Propose { .. }
            | Action::Decide { .. }
            | Action::Result { .. }
            | Action::Rename { .. }
            | Action::Note { .. }
            | Action::Settled { .. }
            | Action::Resolve { .. } => {}
        }
        None
    })
}

// Only the recorded path reserves a reply before the model call.
struct Recorded<'a> {
    policy: &'a mut dyn Recording,
    pending: Option<String>,
    // Set only after the assistant reply is durable. A round number alone
    // cannot distinguish a new user request from a tool continuation.
    after_reply: bool,
}

impl Recorded<'_> {
    fn bind(&mut self, site: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure> {
        if self.after_reply {
            self.policy.bind_after_reply(site)
        } else {
            self.policy.bind(site)
        }
    }
}

struct Driver<'a, 's, 'r, 'q> {
    delivery: Option<Delivery<'q>>,
    begin: u64,
    recording: Option<Recorded<'r>>,
    run: &'a mut Run<'s>,
    turn: Turn,
    context: ai::Context,
    revision: String,
    sampling: ai::Cancellation,
}
impl Driver<'_, '_, '_, '_> {
    fn bind_sample(
        &mut self,
        head: u64,
        round: u16,
    ) -> Result<Option<Arc<dyn ai::Recorder>>, Failure> {
        let Some(recorded) = &mut self.recording else {
            return Ok(self.turn.options.recorder.clone());
        };
        let cancel = &self.turn.options.cancellation;
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        let operation = new_operation()?;
        let reply_anchor = ReplyAnchor::reserve(self.run.session, operation.clone())
            .map_err(|_| Failure::Storage)?;
        // A long prefix can take time. Recheck before handing the binding to
        // the recorder, then check again on return.
        self.run.check_writer()?;
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        let site = Sampling {
            reply_anchor,
            binding: self.run.session.binding(),
            begin: self.begin,
            head,
            round,
            product_revision: &self.revision,
            model: &self.turn.model,
        };
        let bound = recorded.bind(site)?;
        self.run.check_writer()?;
        recorded.pending = Some(operation);
        Ok(Some(bound))
    }

    fn verify_queue(&mut self) -> Result<(), Failure> {
        if let Some(delivery) = &self.delivery {
            delivery.verify(self.run.session)?;
        }
        Ok(())
    }

    fn validate(&self) -> Result<(), Failure> {
        self.run.ui.verify()?;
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
impl agent::Host for Driver<'_, '_, '_, '_> {
    async fn accept_input(
        &mut self,
        kind: agent::InputKind,
        cancel: &ai::Cancellation,
    ) -> Result<bool, Failure> {
        if self.delivery.is_none() || kind == agent::InputKind::Mailbox {
            return Ok(false);
        }
        self.validate()?;
        let Some(delivery) = &mut self.delivery else {
            return Ok(false);
        };
        let Some((sequence, text)) = delivery.receive(self.run, kind, cancel)? else {
            return Ok(false);
        };
        self.run.publish(sequence)?;
        self.context.messages.push(Message::User(text));
        Ok(true)
    }

    fn admit_sample(&mut self) -> Result<(), Failure> {
        self.verify_queue()?;
        self.run.check_writer()
    }

    async fn prepare(&mut self, round: u16) -> Result<agent::Sample, Failure> {
        self.validate()?;
        let head = self
            .run
            .session
            .sampling_head()
            .map_err(|_| Failure::Storage)?;
        self.run.ui.verify()?;
        // Publishing an accepted input can run application code. Check the
        // queue again before allocating an anchor or calling the policy.
        if self.recording.is_some() {
            self.verify_queue()?;
        }
        let recorder = self.bind_sample(head, round)?;
        let o = &self.turn.options;
        let options = ai::CallOptions {
            // AI must see cancellation before send even if the Agent task
            // has not been polled since the recorder returned.
            cancellation: self.sampling.clone(),
            timeout: o.timeout,
            idle_timeout: o.idle_timeout,
            max_attempts: o.max_attempts,
            generation: o.generation.clone(),
            pairing: o.pairing,
            recorder,
            trace: o.trace.clone(),
            adapter: o.adapter.clone(),
        };
        Ok(agent::Sample {
            model: self.turn.model.clone(),
            context: self.context.clone(),
            options,
        })
    }
    fn display(&mut self, e: ai::Event) {
        if self.run.ui.verify().is_err() {
            self.sampling.cancel();
            return;
        }
        if let ai::Event::Text(text) = e {
            self.run.ui.text(&text);
            if self.run.ui.verify().is_err() {
                self.sampling.cancel();
            }
        }
    }
    async fn commit(&mut self, reply: &ai::Reply) -> Result<(), Failure> {
        self.validate()?;
        let calls: Vec<_> = reply
            .calls
            .iter()
            .map(|c| call_key(self.run.product, c).ok_or(Failure::Policy))
            .collect::<Result<_, _>>()?;
        if self.run.session.reuses_driver_id(&calls) {
            return Err(Failure::Duplicate);
        }
        let action = Action::Assistant {
            text: reply.text.clone(),
            calls,
        };
        if let Some(recorded) = &mut self.recording {
            let op = recorded.pending.take().ok_or(Failure::Storage)?;
            self.run.append_at(&op, action)?;
            recorded.after_reply = reply.calls.is_empty();
        } else {
            self.run.append(action)?;
        }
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
        self.run.ui.verify()?;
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
