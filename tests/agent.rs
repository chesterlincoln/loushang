use loushang::{agent::*, ai::*};
use serde_json::{Value, json};

#[derive(Default)]
struct Store {
    first_signal: Option<Cancellation>,
    cancel_on_commit: Option<Cancellation>,
    reused_signal: Option<Cancellation>,
    messages: Vec<Message>,
    attempts: Vec<String>,
    down: bool,
    uncertain: bool,
    batch: u32,
    stop: bool,
    cancel_in_tool: bool,
    repeat: bool,
    visible: Vec<String>,
    broken_stream: bool,
    truncated: bool,
    unknown: bool,
    retry_denied: bool,
    same_id: bool,
    truncated_error: bool,
}
struct Fixture {
    repeat: bool,
    broken: bool,
    truncated: bool,
    unknown: bool,
    retry_denied: bool,
    same_id: bool,
    truncated_error: bool,
}
#[async_trait::async_trait]
impl Adapter for Fixture {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        let denied = r
            .context
            .messages
            .iter()
            .filter(|m| matches!(m, Message::Tool { failed: true, .. }))
            .count();
        if self.retry_denied {
            if r.context
                .messages
                .iter()
                .any(|m| matches!(m,Message::Tool{failed:false,content,..} if content=="accepted"))
            {
                return Ok(json!("verified"));
            }
            if denied > 0 {
                return Ok(json!("retry"));
            }
        }
        Ok(if denied > 0 && !self.repeat {
            Value::Null
        } else {
            json!(r.context.system)
        })
    }
    async fn send(&self, data: &Value, out: &Output) -> Result<(), CallError> {
        if self.truncated_error {
            return Err(CallError::Truncated);
        }
        if self.broken || self.truncated {
            out.emit(Part::Text("partial".into())).await?;
            if self.truncated {
                out.emit(Part::End(Stop::Length)).await?;
            }
            return Ok(());
        }
        if data == "verified" {
            out.emit(Part::Text("verified".into())).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        if data.is_null() {
            out.emit(Part::Text("已拒绝".into())).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        let n: u32 = if data == "retry" {
            1
        } else {
            data.as_str().unwrap().parse().unwrap()
        };
        for index in 0..n {
            out.emit(Part::ToolStart {
                index,
                id: if data == "retry" {
                    "next".into()
                } else if self.same_id {
                    "item0".into()
                } else {
                    format!("item{index}")
                },
                name: if index == 1 && self.unknown {
                    "unregistered"
                } else {
                    "task"
                }
                .into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index,
                fragment: "{}".into(),
            })
            .await?;
        }
        out.emit(Part::End(Stop::ToolUse)).await
    }
}

#[async_trait::async_trait]
impl Host for Store {
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        let mut context = Context::user("request");
        context.system = Some(self.batch.max(1).to_string());
        context.messages.extend(self.messages.clone());
        context.tools.push(Tool {
            name: "task".into(),
            description: "perform a task".into(),
            parameters: json!({"type":"object"}),
        });
        let mut sample = Sample {
            model: Catalog::builtin()
                .unwrap()
                .resolve("deepseek:deepseek-v4-pro")
                .unwrap()
                .clone(),
            context,
            options: CallOptions::with_adapter(Fixture {
                repeat: self.repeat,
                broken: self.broken_stream,
                truncated: self.truncated,
                unknown: self.unknown,
                retry_denied: self.retry_denied,
                same_id: self.same_id,
                truncated_error: self.truncated_error,
            }),
        };
        if let Some(signal) = self.reused_signal.clone() {
            sample.options.cancellation = signal;
        }
        if let Some(signal) = self.first_signal.take() {
            sample.options.cancellation = signal;
        }
        Ok(sample)
    }
    fn display(&mut self, e: Event) {
        if let Event::Text(s) = e {
            self.visible.push(s);
        }
    }
    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        if let Some(signal) = self.cancel_on_commit.take() {
            signal.cancel();
        }
        if self.down {
            return Err(Failure::Storage);
        }
        self.messages.push(reply.clone().into());
        Ok(())
    }
    async fn execute(
        &mut self,
        call: &ToolCall,
        cancel: &Cancellation,
    ) -> Result<Control, Failure> {
        assert!(
            self.messages
                .iter()
                .any(|m| matches!(m,Message::Assistant(r) if r.calls.contains(call)))
        );
        self.attempts.push(call.id.clone());
        if self.cancel_in_tool {
            cancel.cancel();
            tokio::task::yield_now().await;
        }
        if self.uncertain {
            return Err(Failure::Unresolved);
        }
        let allowed = self.retry_denied && call.id == "next";
        self.messages.push(Message::Tool {
            id: call.id.clone(),
            content: if allowed { "accepted" } else { "denied" }.into(),
            failed: !allowed,
        });
        Ok(if self.stop {
            Control::Stop
        } else {
            Control::Continue
        })
    }
}

#[tokio::test]
async fn refusal_is_visible_at_next_sampling_boundary() {
    let mut store = Store {
        batch: 2,
        ..Default::default()
    };
    let report = run(&mut store, Limits::default(), Cancellation::new()).await;
    assert_eq!(
        report,
        Report {
            turns: 2,
            tools: 2,
            exit: Exit::Complete
        }
    );
    assert_eq!(store.attempts, ["item0", "item1"]);
    assert!(
        matches!(store.messages.last(),Some(Message::Assistant(reply)) if reply.text=="已拒绝")
    );
}
#[tokio::test]
async fn no_side_effect_before_commit_or_over_budget() {
    for (down, exit) in [
        (true, Exit::Failed(Failure::Storage)),
        (false, Exit::Budget),
    ] {
        let mut store = Store {
            down,
            batch: 2,
            ..Default::default()
        };
        let report = run(
            &mut store,
            Limits {
                turns: 3,
                tools: if down { 2 } else { 1 },
            },
            Cancellation::new(),
        )
        .await;
        assert_eq!(report.exit, exit);
        assert!(store.messages.is_empty());
        assert!(store.attempts.is_empty());
    }
}
#[tokio::test]
async fn uncertain_first_result_stops_batch_and_next_turn() {
    let mut store = Store {
        uncertain: true,
        batch: 2,
        ..Default::default()
    };
    let report = run(&mut store, Limits::default(), Cancellation::new()).await;
    assert_eq!(report.exit, Exit::Failed(Failure::Unresolved));
    assert_eq!(report.turns, 1);
    assert_eq!(store.attempts, ["item0"]);
}

#[tokio::test]
async fn cancellation_waits_for_result_commit_and_stops_the_batch() {
    let mut store = Store {
        batch: 2,
        cancel_in_tool: true,
        ..Default::default()
    };
    let report = run(&mut store, Limits::default(), Cancellation::new()).await;
    assert_eq!(report.exit, Exit::Failed(Failure::Cancelled));
    assert_eq!(store.attempts, ["item0"]);
    assert!(matches!(store.messages.last(),Some(Message::Tool{id,..}) if id=="item0"));
}

#[tokio::test]
async fn duplicate_on_next_turn_cannot_execute_twice() {
    let mut store = Store {
        repeat: true,
        ..Default::default()
    };
    let report = run(&mut store, Limits::default(), Cancellation::new()).await;
    assert_eq!(report.exit, Exit::Failed(Failure::Duplicate));
    assert_eq!(store.attempts, ["item0"]);
}

#[tokio::test]
async fn partial_display_is_not_a_successful_reply() {
    for truncated in [true, false] {
        let mut store = Store {
            truncated,
            broken_stream: !truncated,
            ..Default::default()
        };
        let report = run(&mut store, Limits::default(), Cancellation::new()).await;
        assert_eq!(store.visible, ["partial"]);
        assert_eq!(
            report.exit,
            if truncated {
                Exit::Truncated
            } else {
                Exit::Failed(Failure::Model(CallError::Protocol))
            }
        );
        assert_eq!(store.messages.len(), usize::from(truncated));
        assert_eq!(report.tools, 0);
    }
}

#[tokio::test]
async fn unknown_second_tool_blocks_the_entire_batch_before_commit() {
    let mut store = Store {
        batch: 2,
        unknown: true,
        ..Default::default()
    };
    let report = run(&mut store, Limits::default(), Cancellation::new()).await;
    assert_eq!(
        report.exit,
        Exit::Failed(Failure::Model(CallError::Protocol))
    );
    assert_eq!(report.tools, 0);
    assert!(store.attempts.is_empty());
    assert!(store.messages.is_empty());
}

#[tokio::test]
async fn adapter_truncation_without_a_reply_is_not_a_tool_proposal() {
    let mut store = Store {
        truncated_error: true,
        ..Default::default()
    };
    let report = run(&mut store, Limits::default(), Cancellation::new()).await;
    assert_eq!(report.exit, Exit::Truncated);
    assert!(store.messages.is_empty() && store.attempts.is_empty());
}

#[tokio::test]
async fn new_run_observes_refusal_uses_new_id_and_gets_approval() {
    let mut store = Store {
        retry_denied: true,
        stop: true,
        ..Default::default()
    };
    let first = run(&mut store, Limits::default(), Cancellation::new()).await;
    assert_eq!(first.exit, Exit::Stopped);
    assert_eq!(store.attempts, ["item0"]);
    let mut resumed = Store {
        messages: store.messages,
        retry_denied: true,
        ..Default::default()
    };
    let second = run(&mut resumed, Limits::default(), Cancellation::new()).await;
    assert_eq!(second.exit, Exit::Complete);
    assert_eq!(resumed.attempts, ["next"]);
    assert_eq!(resumed.visible, ["verified"]);
}

#[tokio::test]
async fn resumed_or_in_batch_duplicate_never_executes() {
    let mut store = Store {
        batch: 2,
        same_id: true,
        ..Default::default()
    };
    let r = run(&mut store, Limits::default(), Cancellation::new()).await;
    assert_eq!(r.exit, Exit::Failed(Failure::Model(CallError::Protocol)));
    assert!(store.messages.is_empty() && store.attempts.is_empty());
    let mut previous = Store {
        stop: true,
        ..Default::default()
    };
    assert_eq!(
        run(&mut previous, Limits::default(), Cancellation::new())
            .await
            .exit,
        Exit::Stopped
    );
    let mut resumed = Store {
        messages: previous.messages,
        repeat: true,
        ..Default::default()
    };
    assert_eq!(
        run(&mut resumed, Limits::default(), Cancellation::new())
            .await
            .exit,
        Exit::Failed(Failure::Duplicate)
    );
    assert!(resumed.attempts.is_empty());
    assert_eq!(resumed.messages.len(), 2);
}

#[tokio::test]
async fn once_committing_only_the_run_can_stop_the_batch() {
    for local in [true, false] {
        let request = Cancellation::new();
        let global = Cancellation::new();
        let mut host = Store {
            first_signal: Some(request.clone()),
            cancel_on_commit: Some(if local {
                request.clone()
            } else {
                global.clone()
            }),
            batch: 2,
            ..Store::default()
        };
        let report = run(&mut host, Limits::default(), global.clone()).await;
        if local {
            assert_eq!(report.exit, Exit::Complete);
            assert_eq!(host.attempts, ["item0", "item1"]);
            assert_eq!(report.turns, 2);
        } else {
            assert_eq!(report.exit, Exit::Failed(Failure::Cancelled));
            assert_eq!(report.tools, 0);
            assert!(host.attempts.is_empty());
            assert!(matches!(&host.messages[..], [Message::Assistant(_)]));
        }
        assert_eq!(request.is_cancelled(), local);
        assert_eq!(global.is_cancelled(), !local);
    }
}

#[tokio::test]
async fn cancellation_does_not_mask_unknown_effect_or_lost_commit() {
    let cancel = Cancellation::new();
    let mut storage = Store {
        cancel_on_commit: Some(cancel.clone()),
        down: true,
        ..Store::default()
    };
    let r = run(&mut storage, Limits::default(), cancel).await;
    assert_eq!(r.exit, Exit::Failed(Failure::Storage));
    assert!(storage.attempts.is_empty());
    let mut unknown = Store {
        cancel_in_tool: true,
        uncertain: true,
        batch: 2,
        ..Store::default()
    };
    let r = run(&mut unknown, Limits::default(), Cancellation::new()).await;
    assert_eq!(r.exit, Exit::Failed(Failure::Unresolved));
    assert_eq!(unknown.attempts, ["item0"]);
}

#[tokio::test]
async fn separate_role_sessions_can_use_the_same_provider_call_id() {
    let mut editor = Store {
        batch: 2,
        ..Store::default()
    };
    let mut inspector = Store {
        stop: true,
        ..Store::default()
    };
    let (a, b) = tokio::join!(
        run(&mut editor, Limits::default(), Cancellation::new()),
        run(&mut inspector, Limits::default(), Cancellation::new())
    );
    assert_eq!(a.exit, Exit::Complete);
    assert_eq!(b.exit, Exit::Stopped);
    assert_eq!(editor.attempts, ["item0", "item1"]);
    assert_eq!(inspector.attempts, ["item0"]);
}

#[tokio::test]
async fn reusing_a_cancelled_sampling_signal_does_not_start_another_request() {
    let shared = Cancellation::new();
    let mut host = Store {
        reused_signal: Some(shared.clone()),
        cancel_on_commit: Some(shared),
        ..Default::default()
    };
    let report = run(&mut host, Limits::default(), Cancellation::new()).await;
    assert_eq!(
        report,
        Report {
            turns: 1,
            tools: 1,
            exit: Exit::Failed(Failure::Cancelled)
        }
    );
    assert_eq!(host.attempts, ["item0"]);
    assert_eq!(host.messages.len(), 2);
}

#[tokio::test]
async fn observe_a_refusal_without_exposing_arguments_or_confusing_it_with_success() {
    use Phase::*;
    let mut store = Store {
        batch: 2,
        ..Default::default()
    };
    let (task, mut reader) = observe(
        &mut store,
        Limits::default(),
        Cancellation::new(),
        EntryPoint::Run,
    );
    assert_eq!(reader.snapshot().phase, Ready);
    let report = task.await;
    let mut phases = vec![];
    let mut sequence = 0;
    while let Some(event) = reader.next().await {
        assert_eq!(sequence, event.sequence);
        sequence += 1;
        let text = format!("{event:?}");
        for hidden in ["已拒绝", "item0", "item1", "denied", "task", "request"] {
            assert!(!text.contains(hidden));
        }
        if event.phase != Preview {
            phases.push((event.turns, event.tools, event.phase));
        }
    }
    assert_eq!(
        phases,
        [
            (0, 0, Ready),
            (0, 0, Started),
            (0, 0, Preparing),
            (1, 0, Sampling),
            (1, 0, ReplyCommitted(Stop::ToolUse)),
            (1, 1, ToolDispatched),
            (1, 1, ToolReturned(Ok(Control::Continue))),
            (1, 2, ToolDispatched),
            (1, 2, ToolReturned(Ok(Control::Continue))),
            (1, 2, Preparing),
            (2, 2, Sampling),
            (2, 2, ReplyCommitted(Stop::Complete)),
            (2, 2, Finished(Exit::Complete))
        ]
    );
    assert_eq!(
        report,
        Report {
            turns: 2,
            tools: 2,
            exit: Exit::Complete
        }
    );
    assert!(
        store
            .messages
            .iter()
            .any(|m| matches!(m, Message::Tool { failed: true, .. }))
    );
    assert!(reader.next().await.is_none());
}

#[tokio::test]
async fn different_runs_do_not_share_exit_or_tool_state() {
    let mut broken = Store {
        uncertain: true,
        batch: 2,
        ..Default::default()
    };
    let mut ok = Store::default();
    let (check, mut log) = observe(
        &mut broken,
        Limits::default(),
        Cancellation::new(),
        EntryPoint::Run,
    );
    let (other, independent) = observe(
        &mut ok,
        Limits::default(),
        Cancellation::new(),
        EntryPoint::Run,
    );
    let (failure, success) = tokio::join!(check, other);
    assert_eq!(success.exit, Exit::Complete);
    assert_eq!(independent.snapshot().phase, Phase::Finished(success.exit));
    assert_eq!(failure.exit, Exit::Failed(Failure::Unresolved));
    assert_eq!(broken.attempts, ["item0"]);
    let mut phases = vec![];
    while let Some(p) = log.next().await {
        phases.push(p.phase);
    }
    assert!(phases.ends_with(&[
        Phase::ToolDispatched,
        Phase::ToolReturned(Err(Failure::Unresolved)),
        Phase::Finished(failure.exit)
    ]));
}
