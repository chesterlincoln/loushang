use super::*;
use loushang::harness::Disposition;

fn manual(s: &mut Session, p: &Notes, id: &str) -> ToolCall {
    let c = ToolCall {
        id: id.into(),
        name: "save".into(),
        arguments: json!({"value":0}),
    };
    s.apply(
        "q",
        Action::Begin {
            prompt: "save".into(),
        },
    )
    .unwrap();
    s.apply(
        "a",
        Action::Assistant {
            text: "".into(),
            calls: vec![call_key(p, &c).unwrap()],
        },
    )
    .unwrap();
    c
}

fn direct<'a>(s: &'a mut Session, p: &'a mut Notes, ui: &'a mut dyn Interaction) -> Run<'a> {
    Run {
        session: s,
        product: p,
        ui,
        approval_timeout: Duration::from_secs(1),
    }
}

#[tokio::test]
async fn manual_stops_before_inspect_answer_or_handoff() {
    for (fault, approved, inspected, entered, failure) in [
        (Fault::Commit(2), 0, 0, 0, Failure::Storage),
        (Fault::Commit(3), 0, 1, 0, Failure::Storage),
        (Fault::Answer, 1, 1, 0, Failure::Storage),
        (Fault::Commit(4), 1, 2, 0, Failure::Unresolved),
        (Fault::ReadOnly(2), 0, 0, 0, Failure::Storage),
        (Fault::ReadOnly(3), 0, 1, 0, Failure::Storage),
        (Fault::ReadOnlyAnswer, 1, 1, 0, Failure::Storage),
        (Fault::ReadOnly(4), 1, 2, 0, Failure::Unresolved),
        (Fault::Entered, 1, 2, 1, Failure::Unresolved),
    ] {
        let dir = directory();
        let path = dir.path().join("writer.json");
        let mut p = Notes {
            during: (fault == Fault::Entered).then(|| path.clone()),
            ..Notes::default()
        };
        let mut s = Session::open(dir.path(), binding("writer")).unwrap();
        let mut ui = Breakpoint {
            path: &path,
            fault,
            denied: false,
            approvals: 0,
        };
        let c = manual(&mut s, &p, "A");
        ui.committed(&s.since(1).unwrap()[0]);
        let out = direct(&mut s, &mut p, &mut ui)
            .handle(&c, &Cancellation::new())
            .await;
        assert_eq!(out.unwrap_err(), failure);
        assert_eq!(
            (ui.approvals, p.checks.load(SeqCst), p.entered.len()),
            (approved, inspected, entered)
        );
        ui.restore(s.since(0).unwrap());
        assert_eq!(s.recover(), Err(Error::Io));
        drop(s);
        let mut s = Session::open(dir.path(), binding("writer")).unwrap();
        if failure == Failure::Unresolved {
            assert_eq!(s.state(), &State::Unresolved(call_key(&p, &c).unwrap()));
        } else {
            assert_eq!(s.state(), &State::Idle);
        }
        assert!(matches!(
            direct(&mut s, &mut p, &mut ui)
                .handle(&c, &Cancellation::new())
                .await,
            Err(Failure::Policy)
        ));
        assert_eq!(p.entered.len(), entered);
    }
}

#[tokio::test]
async fn observed_and_refused_commits_remain_facts_but_cannot_launch_another_call() {
    for via_agent in [false, true] {
        for (observe, after, checks, approvals) in [
            (true, 2, 0, 0),
            (true, 3, 1, 0),
            (false, 3, 1, 0),
            (false, 4, 1, 1),
        ] {
            for fault in [Fault::Commit(after), Fault::ReadOnly(after)] {
                run_read_or_refuse(via_agent, observe, after, checks, approvals, fault).await;
            }
        }
    }
}

async fn run_read_or_refuse(
    via_agent: bool,
    observe: bool,
    after: u64,
    checks: usize,
    approvals: usize,
    fault: Fault,
) {
    let dir = directory();
    let path = dir.path().join("writer.json");
    let mut s = Session::open(dir.path(), binding("writer")).unwrap();
    let mut p = Notes {
        observe,
        ..Notes::default()
    };
    let mut ui = Breakpoint {
        path: &path,
        fault,
        denied: true,
        approvals: 0,
    };
    if via_agent {
        let mut ledger = Ledger {
            calls: vec![],
            break_at: None,
            counts: Arc::default(),
        };
        let result = start(&mut s, &mut p, &mut ui, Mode::Bound, &mut ledger).await;
        assert!(matches!(result, Err(Failure::Storage)));
        assert_eq!(ledger.counts.send.load(SeqCst), 1);
        assert_eq!(ledger.calls, [(1, 1)]);
    } else {
        let c = manual(&mut s, &p, "A");
        ui.committed(&s.since(1).unwrap()[0]);
        let out = direct(&mut s, &mut p, &mut ui)
            .handle(&c, &Cancellation::new())
            .await;
        if after == 2 || (!observe && after == 3) {
            assert_eq!(out.unwrap_err(), Failure::Storage);
        } else {
            assert_eq!(out.unwrap().failed, !observe);
            assert_eq!(s.recover(), Err(Error::Io));
        }
    }
    assert_eq!(
        (ui.approvals, p.checks.load(SeqCst), p.entered.len()),
        (approvals, checks, 0)
    );
    let history = s.since(0).unwrap().to_vec();
    assert_eq!(history.len() as u64, after);
    match (observe, after, &history.last().unwrap().action) {
        (true, 2, Action::Assistant { .. })
        | (false, 3, Action::Propose { .. })
        | (false, 4, Action::Decide { approve: false, .. }) => (),
        (
            true,
            3,
            Action::Observe {
                content,
                failed: false,
                ..
            },
        ) if content == "read" => (),
        _ => panic!(),
    }
    ui.restore(s.since(0).unwrap());
    assert_eq!(s.recover(), Err(Error::Io));
    drop(s);
    let mut reopened = Session::open(dir.path(), binding("writer")).unwrap();
    assert_eq!(reopened.state(), &State::Idle);
    assert_eq!(&reopened.since(0).unwrap()[..history.len()], history);
    assert!(matches!(
        reopened.since(after).unwrap(),
        [Entry {
            action: Action::Interrupt,
            ..
        }]
    ));
    assert!(matches!(reopened.take_execution(), Err(Error::State)));
}

#[derive(Clone, Copy, Debug)]
enum Answer {
    Deny,
    Cancel,
    Timeout,
    CancelAtIntent,
}

struct Interrupted<'a> {
    path: &'a Path,
    answer: Answer,
    token: Cancellation,
    lost: bool,
}
#[async_trait::async_trait]
impl Interaction for Interrupted<'_> {
    fn text(&mut self, _: &str) {}
    fn committed(&mut self, e: &Entry) {
        if e.sequence == 4 && matches!(self.answer, Answer::CancelAtIntent) {
            self.token.cancel();
            if self.lost {
                disconnect(self.path);
            }
        }
    }
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        if self.lost && !matches!(self.answer, Answer::CancelAtIntent) {
            disconnect(self.path);
        }
        match self.answer {
            Answer::Deny => Some(false),
            Answer::Cancel => {
                self.token.cancel();
                Some(true)
            }
            Answer::Timeout => std::future::pending().await,
            Answer::CancelAtIntent => Some(true),
        }
    }
}

#[tokio::test]
async fn refusal_timeout_and_cancellation_with_and_without_lost_writer() {
    for via_agent in [false, true] {
        for lost in [true, false] {
            for answer in [
                Answer::Deny,
                Answer::Cancel,
                Answer::Timeout,
                Answer::CancelAtIntent,
            ] {
                // A healthy post-intent cancellation needs a cooperative executor.
                if !lost && matches!(answer, Answer::CancelAtIntent) {
                    continue;
                }
                if via_agent && !lost && matches!(answer, Answer::Deny) {
                    continue;
                }
                interrupt(via_agent, lost, answer).await;
            }
        }
    }
}

async fn interrupt(via_agent: bool, lost: bool, answer: Answer) {
    let dir = directory();
    let path = dir.path().join("writer.json");
    let mut s = Session::open(dir.path(), binding("writer")).unwrap();
    let mut p = Notes::default();
    let token = Cancellation::new();
    let mut ui = Interrupted {
        path: &path,
        answer,
        token: token.clone(),
        lost,
    };
    let unresolved = matches!(answer, Answer::CancelAtIntent);
    if via_agent {
        let events = Arc::<Probe>::default();
        let mut turn = Turn::new(model());
        turn.options = ai::CallOptions::with_adapter(Local(events.clone()));
        turn.options.cancellation = token;
        let out = direct(&mut s, &mut p, &mut ui)
            .start("save", "draft", turn)
            .await;
        if unresolved {
            assert!(
                matches!(out,Ok(Start::Finished(r)) if r.exit==Exit::Failed(Failure::Unresolved))
            );
        } else if lost {
            assert!(matches!(out, Err(Failure::Storage)));
        } else {
            let failure = if matches!(answer, Answer::Cancel) {
                Failure::Cancelled
            } else {
                Failure::Policy
            };
            assert!(matches!(out,Ok(Start::Finished(r)) if r.exit==Exit::Failed(failure)));
        }
        assert_eq!(events.send.load(SeqCst), 1);
    } else {
        let c = manual(&mut s, &p, "A");
        let out = direct(&mut s, &mut p, &mut ui).handle(&c, &token).await;
        match (lost, answer) {
            (true, Answer::CancelAtIntent) => assert_eq!(out.unwrap_err(), Failure::Unresolved),
            (true, _) => assert_eq!(out.unwrap_err(), Failure::Storage),
            (false, Answer::Deny) => assert!(out.unwrap().failed),
            (false, Answer::Timeout) => assert_eq!(out.unwrap_err(), Failure::Policy),
            (false, Answer::Cancel) => assert_eq!(out.unwrap_err(), Failure::Cancelled),
            _ => panic!(),
        }
    }
    assert!(p.entered.is_empty());
    if lost {
        fs::rename(path.with_extension("hold"), &path).unwrap();
        assert_eq!(s.recover(), Err(Error::Io));
        assert_eq!(s.since(0).unwrap().len(), if unresolved { 4 } else { 3 });
    }
    drop(s);
    let mut s = Session::open(dir.path(), binding("writer")).unwrap();
    assert_eq!(matches!(s.state(), State::Unresolved(_)), unresolved);
    if !unresolved {
        assert_eq!(s.state(), &State::Idle);
    }
    assert!(matches!(s.take_execution(), Err(Error::State)));
    println!("agent={via_agent} lost={lost} answer={answer:?} effects=0 unresolved={unresolved}");
}

#[tokio::test]
async fn only_original_executor_can_settle_its_own_interrupted_call() {
    let dir = directory();
    let path = dir.path().join("writer.json");
    let mut s = Session::open(dir.path(), binding("writer")).unwrap();
    let mut p = Notes::default();
    let a = manual(&mut s, &p, "A");
    let key = call_key(&p, &a).unwrap();
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let at = s
        .apply(
            "offer",
            Action::Propose {
                call: key.clone(),
                version: key.clone(),
                summary: "save".into(),
                expires: time + 60,
            },
        )
        .unwrap();
    let decision = Action::Decide {
        proposal: at.sequence,
        approve: true,
        version: key.clone(),
        now: time,
    };
    let permit = s.apply("allow", decision.clone()).unwrap();
    assert!(permit.fresh && permit.permits_execution());
    let original = s.take_execution().unwrap();
    assert!(matches!(s.take_execution(), Err(Error::State)));
    p.during = Some(path.clone());
    let actual = p.perform(&a, &key, &Cancellation::new()).await.unwrap();
    assert!(!actual.failed);
    assert_eq!(
        s.apply(
            "result",
            Action::Result {
                call: key.clone(),
                content: actual.content,
                failed: false
            }
        ),
        Err(Error::Io)
    );
    let proof = original.confirm(Disposition::Succeeded);
    assert_eq!(s.reconcile("settle", &proof), Err(Error::Io));
    drop(s);
    fs::rename(path.with_extension("hold"), &path).unwrap();
    let mut s = Session::open(dir.path(), binding("writer")).unwrap();
    assert_eq!(s.state(), &State::Unresolved(key.clone()));
    let settled = s.reconcile("settle", &proof).unwrap();
    assert!(settled.fresh && !settled.permits_execution());
    assert_eq!(
        s.since(5).unwrap()[0].action,
        Action::Settled {
            decision: 4,
            call: key,
            outcome: Disposition::Succeeded
        }
    );
    assert_eq!(s.state(), &State::Idle);
    assert!(!s.apply("allow", decision).unwrap().permits_execution());
    assert_eq!(p.entered, ["A"]);
    // Run receives no reporting proof. Its later, separate call must stay unresolved.
    let mut ui = Breakpoint {
        path: &path,
        fault: Fault::None,
        denied: false,
        approvals: 0,
    };
    let mut ledger = Ledger {
        calls: vec![],
        break_at: None,
        counts: Arc::default(),
    };
    p.during = Some(path.clone());
    let result = start(&mut s, &mut p, &mut ui, Mode::Plain, &mut ledger).await;
    assert!(matches!(result,Ok(Start::Finished(r)) if r.exit==Exit::Failed(Failure::Unresolved)));
    drop(s);
    fs::rename(path.with_extension("hold"), &path).unwrap();
    let mut s = Session::open(dir.path(), binding("writer")).unwrap();
    let pos = s.since(0).unwrap().len();
    let old = s.reconcile("settle", &proof).unwrap();
    assert!(!old.fresh && !old.permits_execution() && old.sequence == settled.sequence);
    assert_eq!(s.reconcile("another", &proof), Err(Error::State));
    assert!(matches!(s.take_execution(), Err(Error::State)));
    assert!(matches!(
        start(&mut s, &mut p, &mut ui, Mode::Plain, &mut ledger).await,
        Ok(Start::Replayed(7))
    ));
    assert!(matches!(s.state(), State::Unresolved(_)));
    assert_eq!(s.since(0).unwrap().len(), pos);
    assert_eq!(p.entered, ["A", "op0"]);
    assert_eq!(ledger.counts.send.load(SeqCst), 1);
    println!("A=Succeeded settled once, op0=Unresolved frozen after stale proof, executions=2");
}

struct Switched<'a>(&'a Path);
#[async_trait::async_trait]
impl Interaction for Switched<'_> {
    fn text(&mut self, _: &str) {}
    fn committed(&mut self, e: &Entry) {
        if e.sequence == 4 {
            // A second real writer cannot acquire the original lock.
            assert!(matches!(
                Session::open(self.0, binding("writer")),
                Err(Error::Busy)
            ));
            std::fs::rename(self.0, self.0.with_extension("held")).unwrap();
            std::fs::create_dir(self.0).unwrap();
            std::fs::set_permissions(self.0, fs::Permissions::from_mode(0o700)).unwrap();
            // Another writer can use the replacement root. It must stay empty.
            let replacement = Session::open(self.0, binding("writer")).unwrap();
            assert!(replacement.since(0).unwrap().is_empty());
        }
    }
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        Some(true)
    }
}

#[tokio::test]
async fn an_empty_same_named_root_is_not_the_original_session() {
    let outer = directory();
    let root = outer.path().join("session");
    fs::create_dir(&root).unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    let mut s = Session::open(&root, binding("writer")).unwrap();
    let mut p = Notes::default();
    let c = manual(&mut s, &p, "A");
    let out = direct(&mut s, &mut p, &mut Switched(&root))
        .handle(&c, &Cancellation::new())
        .await;
    assert_eq!(out.unwrap_err(), Failure::Unresolved);
    assert!(p.entered.is_empty());
    drop(s);
    let replacement = Session::open(&root, binding("writer")).unwrap();
    assert!(replacement.since(0).unwrap().is_empty());
    let original = Session::open(root.with_extension("held"), binding("writer")).unwrap();
    assert_eq!(
        original.state(),
        &State::Unresolved(call_key(&p, &c).unwrap())
    );
}

struct Late;
#[async_trait::async_trait]
impl Interaction for Late {
    fn text(&mut self, _: &str) {}
    fn committed(&mut self, e: &Entry) {
        if matches!(e.action, Action::Propose { .. }) {
            std::thread::sleep(Duration::from_millis(1050));
        }
    }
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        panic!("proposal already expired")
    }
}

#[tokio::test]
async fn elapsed_proposal_is_not_shown_for_approval() {
    let dir = directory();
    let mut s = Session::open(dir.path(), binding("writer")).unwrap();
    let mut p = Notes::default();
    let c = manual(&mut s, &p, "A");
    let out = direct(&mut s, &mut p, &mut Late)
        .handle(&c, &Cancellation::new())
        .await;
    assert_eq!(out.unwrap_err(), Failure::Policy);
    assert!(p.entered.is_empty());
    assert_eq!(s.state(), &State::Idle);
    assert!(matches!(
        s.since(3).unwrap(),
        [Entry {
            action: Action::Finish { success: false, .. },
            ..
        }]
    ));
}
