// Reopen the session with new runtimes. A durable preparation, a completed
// admission and the adapter's actual response are three different facts.
use super::*;

struct Accept(Arc<AtomicUsize>);
#[async_trait::async_trait]
impl ai::Adapter for Accept {
    fn supports_assistant_text(&self) -> bool {
        true
    }
    fn prepare(&self, r: ai::Request<'_>) -> Result<Value, CallError> {
        let rows = r
            .context
            .messages
            .iter()
            .map(|message| match message {
                ai::Message::User(q) => Ok(json!({"user":q})),
                ai::Message::AssistantText(s) => Ok(json!({"assistant":s})),
                _ => Err(CallError::Unsupported),
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(json!({"messages":rows.len(),"rows":rows}))
    }
    async fn send(&self, _: &Value, out: &ai::Output) -> Result<(), CallError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        out.emit(ai::Part::Text("出发日期".into())).await?;
        out.emit(ai::Part::End(ai::Stop::Complete)).await
    }
}

#[test]
fn task_replay_after_reopening_both_journals_does_not_bind_or_send() {
    let root = private();
    let (roots, writer) = Roots::new();
    let mut last = writer.confirmed();
    drop(writer);
    let sends = Arc::new(AtomicUsize::new(0));
    for (i, (operation, prompt)) in [
        ("date", "下周一"),
        ("date", "下周一"),
        ("date", "now"),
        ("place", "上海"),
    ]
    .into_iter()
    .enumerate()
    {
        last = Worker::run(|worker| {
            let roots = &roots;
            let root = &root;
            let sends = &sends;
            async move {
                let audit = Audit {
                    binds: i as u8,
                    ..Audit::default()
                };
                let lease = audit.host.permit.lease().unwrap();
                let (d, c) = roots.open();
                let journal = Journal::resume(SOURCE, last, &d, &c).unwrap();
                let mut gate = Gate::new(&worker, lease, journal, audit);
                let mut turn = Turn::new(model());
                turn.options = ai::CallOptions::with_adapter(Accept(sends.clone()));
                turn.include_history = true;
                let mut session = Session::open(
                    root.path(),
                    Binding {
                        session: "journey".into(),
                        product: "planning".into(),
                        workspace: "alpha".into(),
                        model: turn.model.id().to_string(),
                    },
                )
                .unwrap();
                let r = Run {
                    session: &mut session,
                    product: &mut Search,
                    ui: &mut Search,
                    approval_timeout: WAIT,
                }
                .start_recorded(operation, prompt, turn, &mut gate)
                .await;
                if let Ok(Start::Finished(report)) = &r {
                    eprintln!("step {i} {:?}", report.exit);
                }
                let done = gate.retire().await.unwrap();
                assert_eq!(done.failure, None);
                match i {
                    1 => assert!(matches!(r, Ok(Start::Replayed(1)))),
                    2 => assert!(matches!(r, Err(Failure::Duplicate))),
                    _ => {
                        assert!(
                            matches!(r,Ok(Start::Finished(report)) if report.exit==Exit::Complete)
                        )
                    }
                }
                let fresh = usize::from(i == 0 || i == 3);
                assert_eq!(done.authority.binds as usize, i + fresh);
                assert_eq!(done.authority.receipts.len(), fresh);
                let tip = done.journal.confirmed();
                assert_eq!(tip.count, last.count + fresh as u32);
                assert_eq!(sends.load(Ordering::SeqCst), tip.count as usize);
                drop(done);
                let read = journal::inspect(SOURCE, last, &d, &c).unwrap();
                assert_eq!(read.observed(), tip);
                if i == 3 {
                    let item = read.read(tip).unwrap();
                    let body: Value = serde_json::from_slice(item.input().prepared()).unwrap();
                    assert_eq!(body["messages"], 3);
                    assert_eq!(
                        body["rows"],
                        json!([{"user":"下周一"},{"assistant":"出发日期"},{"user":"上海"}])
                    );
                }
                tip
            }
        })
        .unwrap();
    }
}
