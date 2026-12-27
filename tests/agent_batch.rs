//! A host keeps the full ledger even if a later prompt omits an old ID.
use loushang::{agent::*, ai::*};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};

#[derive(Clone, Copy)]
enum Batch {
    Three,
    Duplicate,
    Broken,
    Lost,
    Repeat,
    TrimAfterTools,
    Invalid,
    UnknownName,
    Large(usize),
}

#[derive(Debug, PartialEq)]
enum Step {
    Sampled(u16),
    Prepare,
    Sent,
    Committed(Vec<String>),
    Enter(String),
    Saved(String, bool),
    Uncertain(String),
}

#[derive(Default, Clone)]
struct Trace(Arc<Mutex<Vec<Step>>>);

impl Trace {
    fn push(&self, step: Step) {
        self.0.lock().unwrap().push(step);
    }

    fn steps(&self) -> Vec<Step> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

struct Provider(Batch, Trace);

#[async_trait::async_trait]
impl Adapter for Provider {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        self.1.push(Step::Prepare);
        Ok(json!(
            r.context
                .messages
                .iter()
                .filter_map(|message| {
                    if let Message::Tool { id, failed, .. } = message {
                        Some((id, failed))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        ))
    }

    async fn send(&self, prepared: &Value, out: &Output) -> Result<(), CallError> {
        self.1.push(Step::Sent);
        if !matches!(self.0, Batch::Repeat) && !prepared.as_array().unwrap().is_empty() {
            out.emit(Part::Text(prepared.to_string())).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        self.0.propose(out).await?;
        match self.0 {
            Batch::Lost => Err(CallError::OutcomeUnknown),
            Batch::Broken => Ok(()),
            _ => out.emit(Part::End(Stop::ToolUse)).await,
        }
    }
}

impl Batch {
    async fn propose(self, out: &Output) -> Result<(), CallError> {
        match self {
            Batch::Repeat => proposal(out, 0, "c", "list", json!({"n":30}).to_string()).await,
            Batch::Large(size) => {
                proposal(out, 0, "a", "list", json!({"v": vec![0;size]}).to_string()).await
            }
            _ => {
                for (index, id) in [(0, "a"), (1, "b"), (2, "c")] {
                    let (id, name, fragment) = self.fields(index, id);
                    proposal(out, index, id, name, fragment).await?;
                }
                Ok(())
            }
        }
    }

    fn fields(self, index: u32, id: &str) -> (&str, &'static str, String) {
        let valid = json!({"n":index}).to_string();
        match (self, index) {
            (Batch::Duplicate, 2) => ("a", "list", valid),
            (Batch::UnknownName, 2) => (id, "unlisted", valid),
            (Batch::Invalid, 2) => (id, "list", "{".into()),
            _ => (id, "list", valid),
        }
    }
}

async fn proposal(
    out: &Output,
    index: u32,
    id: &str,
    name: &str,
    fragment: String,
) -> Result<(), CallError> {
    out.emit(Part::ToolStart {
        index,
        id: id.into(),
        name: name.into(),
    })
    .await?;
    out.emit(Part::Arguments { index, fragment }).await
}

#[derive(Clone, Copy)]
enum Second {
    ConfirmedFailure,
    Unresolved,
}

struct Ledger {
    history: Context,
    reserved: HashSet<String>,
    commit_entries: usize,
    hide_history: bool,
    trace: Trace,
    batch: Batch,
    second: Second,
}

impl Ledger {
    fn new(batch: Batch) -> Self {
        let mut history = Context::user("check");
        history.tools.push(Tool {
            name: "list".into(),
            description: "one".into(),
            parameters: json!({"type":"object"}),
        });
        Self {
            history,
            reserved: HashSet::new(),
            commit_entries: 0,
            hide_history: false,
            trace: Trace::default(),
            batch,
            second: Second::ConfirmedFailure,
        }
    }
    async fn check(&mut self, tools: u16, expected: Exit, turns: u16, entered: u16) -> Vec<Step> {
        let report = run(self, Limits { turns: 2, tools }, Cancellation::new()).await;
        assert_eq!(
            report,
            Report {
                turns,
                tools: entered,
                exit: expected
            }
        );
        self.trace.steps()
    }
}

#[async_trait::async_trait]
impl Host for Ledger {
    async fn prepare(&mut self, turn: u16) -> Result<Sample, Failure> {
        self.trace.push(Step::Sampled(turn));
        let model = Catalog::from_json(include_str!("../data/lab.json"))
            .unwrap()
            .resolve("lab/writer")
            .unwrap()
            .clone();
        let trimmed = turn == 2 && matches!(self.batch, Batch::TrimAfterTools);
        let batch = if trimmed { Batch::Repeat } else { self.batch };
        let mut context = self.history.clone();
        if trimmed || self.hide_history {
            context.messages.retain(|m| matches!(m, Message::User(_)));
        }
        Ok(Sample {
            model,
            context,
            options: CallOptions::with_adapter(Provider(batch, self.trace.clone())),
        })
    }
    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        self.commit_entries += 1;
        if reply.calls.iter().any(|c| self.reserved.contains(&c.id)) {
            return Err(Failure::Duplicate);
        }
        let ids: Vec<_> = reply.calls.iter().map(|c| c.id.clone()).collect();
        self.reserved.extend(ids.iter().cloned());
        self.history.messages.push(reply.clone().into());
        self.trace.push(Step::Committed(ids));
        Ok(())
    }
    async fn execute(&mut self, call: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        self.trace.push(Step::Enter(call.id.clone()));
        if call.id == "b" && matches!(self.second, Second::Unresolved) {
            self.trace.push(Step::Uncertain(call.id.clone()));
            return Err(Failure::Unresolved);
        }
        let failed = call.id == "b";
        self.history.messages.push(Message::Tool {
            id: call.id.clone(),
            content: if failed { "denied" } else { "ok" }.into(),
            failed,
        });
        self.trace.push(Step::Saved(call.id.clone(), failed));
        Ok(Control::Continue)
    }
}

use Step::{Committed, Enter, Prepare, Sampled, Saved, Sent, Uncertain};

#[tokio::test]
async fn no_invalid_tail_or_missing_budget_can_release_a_prefix() {
    for batch in [
        Batch::Duplicate,
        Batch::Broken,
        Batch::Invalid,
        Batch::UnknownName,
    ] {
        let mut host = Ledger::new(batch);
        let trace = host
            .check(3, Exit::Failed(Failure::Model(CallError::Protocol)), 1, 0)
            .await;
        assert_eq!(trace, [Sampled(1), Prepare, Sent]);
        assert_eq!(host.commit_entries, 0);
        assert!(host.reserved.is_empty());
    }
    let mut host = Ledger::new(Batch::Three);
    assert_eq!(
        host.check(2, Exit::Budget, 1, 0).await,
        [Sampled(1), Prepare, Sent]
    );
    assert!(host.reserved.is_empty());
    assert_eq!(host.commit_entries, 0);
}

#[tokio::test]
async fn uncertain_transport_after_tool_fragments_is_not_a_protocol_error() {
    let mut host = Ledger::new(Batch::Lost);
    assert_eq!(
        host.check(
            3,
            Exit::Failed(Failure::Model(CallError::OutcomeUnknown)),
            1,
            0
        )
        .await,
        [Sampled(1), Prepare, Sent]
    );
    assert_eq!(host.commit_entries, 0);
    assert!(host.reserved.is_empty());
}

#[tokio::test]
async fn hidden_old_id_rejects_the_batch_only_in_its_own_session() {
    let mut first = Ledger::new(Batch::Three);
    first.reserved.insert("c".into());
    assert_eq!(
        first.check(3, Exit::Failed(Failure::Duplicate), 1, 0).await,
        [Sampled(1), Prepare, Sent]
    );
    assert_eq!(first.commit_entries, 1);
    assert_eq!(first.reserved, HashSet::from(["c".into()]));
    assert_eq!(first.history.messages.len(), 1);
    let mut next = Ledger::new(Batch::Three);
    let trace = next.check(3, Exit::Complete, 2, 3).await;
    assert_eq!(
        trace,
        [
            Sampled(1),
            Prepare,
            Sent,
            Committed(vec!["a".into(), "b".into(), "c".into()]),
            Enter("a".into()),
            Saved("a".into(), false),
            Enter("b".into()),
            Saved("b".into(), true),
            Enter("c".into()),
            Saved("c".into(), false),
            Sampled(2),
            Prepare,
            Sent,
            Committed(vec![])
        ]
    );
    assert_eq!(
        &next.history.messages[2..5],
        &[
            ("a", "ok", false),
            ("b", "denied", true),
            ("c", "ok", false)
        ]
        .map(|(id, content, failed)| Message::Tool {
            id: id.into(),
            content: content.into(),
            failed
        })
    );
    assert!(
        matches!(next.history.messages.last(),Some(Message::Assistant(r)) if r.text==r#"[["a",false],["b",true],["c",false]]"#)
    );
}

#[tokio::test]
async fn the_first_result_survives_an_unconfirmed_second_delivery() {
    let mut host = Ledger::new(Batch::Three);
    host.second = Second::Unresolved;
    assert_eq!(
        host.check(3, Exit::Failed(Failure::Unresolved), 1, 2).await,
        [
            Sampled(1),
            Prepare,
            Sent,
            Committed(vec!["a".into(), "b".into(), "c".into()]),
            Enter("a".into()),
            Saved("a".into(), false),
            Enter("b".into()),
            Uncertain("b".into())
        ]
    );
    assert_eq!(
        host.reserved,
        HashSet::from(["a".into(), "b".into(), "c".into()])
    );
    assert_eq!(host.history.messages.len(), 3);
    assert_eq!(host.commit_entries, 1);
    assert!(
        matches!(host.history.messages.last(),Some(Message::Tool{id,failed:false,..}) if id=="a")
    );
}

#[tokio::test]
async fn a_limit_after_an_effect_does_not_retry_or_erase_the_result() {
    for (size, exit) in [
        (65531, Exit::Complete),
        (65532, Exit::Failed(Failure::Model(CallError::Limit))),
    ] {
        let mut host = Ledger::new(Batch::Large(size));
        let mut expected = vec![
            Sampled(1),
            Prepare,
            Sent,
            Committed(vec!["a".into()]),
            Enter("a".into()),
            Saved("a".into(), false),
            Sampled(2),
        ];
        if exit == Exit::Complete {
            expected.extend([Prepare, Sent, Committed(vec![])]);
        }
        assert_eq!(host.check(1, exit, 2, 1).await, expected);
        let Message::Assistant(reply) = &host.history.messages[1] else {
            panic!("missing large proposal")
        };
        assert_eq!(
            reply.calls[0].arguments["v"].as_array().unwrap().len(),
            size
        );
        assert!(
            matches!(host.history.messages.get(2),Some(Message::Tool{id,failed:false,..}) if id=="a")
        );
    }
}

fn check_original_call(host: &Ledger) {
    let Message::Assistant(proposal) = &host.history.messages[1] else {
        panic!("missing proposal")
    };
    assert_eq!(proposal.calls[2].id, "c");
    assert_eq!(proposal.calls[2].arguments, json!({"n":2}));
}

#[tokio::test]
async fn prior_call_ids_are_checked_by_the_first_layer_that_can_see_them() {
    for hidden in [false, true] {
        let mut host = Ledger::new(Batch::Three);
        host.check(3, Exit::Complete, 2, 3).await;
        check_original_call(&host);
        assert_eq!(host.commit_entries, 2);
        host.history
            .messages
            .push(Message::User("new request".into()));
        host.hide_history = hidden;
        host.batch = Batch::Repeat;
        let before = host.history.messages.clone();
        assert_eq!(
            host.check(1, Exit::Failed(Failure::Duplicate), 1, 0).await,
            [Sampled(1), Prepare, Sent]
        );
        assert_eq!(host.commit_entries, 2 + usize::from(hidden));
        assert_eq!(host.history.messages, before);
    }
}

#[tokio::test]
async fn current_run_remembers_ids_across_prompt_reduction() {
    let mut host = Ledger::new(Batch::TrimAfterTools);
    let steps = host.check(4, Exit::Failed(Failure::Duplicate), 2, 3).await;
    check_original_call(&host);
    assert_eq!(host.commit_entries, 1);
    assert_eq!(&steps[steps.len() - 3..], [Sampled(2), Prepare, Sent]);
    assert_eq!(host.history.messages.len(), 5);
}
