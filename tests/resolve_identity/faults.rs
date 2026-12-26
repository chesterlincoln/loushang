//! Disrupt the real Driver at an observed commit, without test switches in production.
use super::*;
use std::{env, fs, path::Path, process::Command};

struct Breakpoint<'a> {
    after: u64,
    remove_log_name: Option<&'a Path>,
    approvals: usize,
}

#[async_trait::async_trait]
impl Interaction for Breakpoint<'_> {
    fn text(&mut self, _: &str) {}

    fn committed(&mut self, e: &Entry) {
        if e.sequence != self.after {
            return;
        }
        if let Some(log) = self.remove_log_name {
            fs::rename(log, log.with_extension("hold")).unwrap();
        } else {
            // Stop the child before the caller can receive the receipt.
            std::process::exit(73);
        }
    }

    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        self.approvals += 1;
        Some(true)
    }
}

async fn drive(s: &mut Session, p: &mut Notes, ui: &mut dyn Interaction) -> Result<Start, Failure> {
    Run {
        session: s,
        product: p,
        ui,
        approval_timeout: Duration::from_secs(30),
    }
    .start("save", "draft", turn(Case::Exact, Arc::default()))
    .await
}

#[tokio::test]
async fn lost_writer_before_batch_proposal_decision_or_finish_cannot_retry() {
    for (after, approvals, effects) in [(1, 0, 0), (2, 0, 0), (3, 1, 0), (9, 2, 2)] {
        let dir = directory();
        let path = dir.path().join("writer.json");
        let mut s = Session::open(dir.path(), binding("writer")).unwrap();
        let mut p = Notes::default();
        let mut ui = Breakpoint {
            after,
            remove_log_name: Some(&path),
            approvals: 0,
        };
        assert!(matches!(
            drive(&mut s, &mut p, &mut ui).await,
            Err(Failure::Storage)
        ));
        assert_eq!((ui.approvals, p.entered.len()), (approvals, effects));
        fs::rename(path.with_extension("hold"), &path).unwrap();
        assert_eq!(s.recover(), Err(Error::Io));
        drop(s);
        let mut reopened = Session::open(dir.path(), binding("writer")).unwrap();
        assert!(matches!(
            reopened.since(after).unwrap(),
            [Entry {
                action: Action::Interrupt,
                ..
            }]
        ));
        assert_eq!(reopened.state(), &State::Idle);
        assert!(matches!(
            drive(&mut reopened, &mut p, &mut ui).await,
            Ok(Start::Replayed(1))
        ));
        assert_eq!((ui.approvals, p.entered.len()), (approvals, effects));
        println!("lost writer after={after} approvals={approvals} effects={effects} replay=#1");
    }
}

#[tokio::test]
async fn process_exit_at_committed_edges() {
    const POINT: &str = "LOUSHANG_HR01_TEST_EDGE";
    if let Ok(n) = env::var(POINT) {
        let mut s = Session::open(env::current_dir().unwrap(), binding("child")).unwrap();
        let mut ui = Breakpoint {
            after: n.parse().unwrap(),
            remove_log_name: None,
            approvals: 0,
        };
        let _ = drive(&mut s, &mut Notes::default(), &mut ui).await;
        panic!("requested breakpoint was not reached");
    }
    for edge in [1, 2, 3, 4, 5, 9, 10] {
        let dir = directory();
        let result = Command::new(env::current_exe().unwrap())
            .args(["--exact", "faults::process_exit_at_committed_edges"])
            .env(POINT, edge.to_string())
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(73), "{result:?}");
        verify_recovery(dir.path(), edge).await;
    }
}

async fn verify_recovery(dir: &Path, edge: u64) {
    let snap = Session::inspect(dir, &binding("child")).unwrap().unwrap();
    assert_eq!(snap.revision(), edge);
    let history = snap.since(0).unwrap();
    let tool_batches = history
        .iter()
        .filter_map(|e| match &e.action {
            Action::Assistant { calls, .. } if !calls.is_empty() => Some(calls),
            _ => None,
        })
        .collect::<Vec<_>>();
    let mut p = Notes::default();
    let expected = [call("op0", 0), call("op1", 1)].map(|c| call_key(&p, &c).unwrap());
    assert_eq!(tool_batches.len(), usize::from(edge >= 2));
    if edge >= 2 {
        assert_eq!(tool_batches[0], &expected);
    }
    let mut s = Session::open(dir, binding("child")).unwrap();
    if edge == 4 {
        assert_eq!(s.state(), &State::Unresolved(expected[0].clone()));
    } else {
        assert_eq!(s.state(), &State::Idle);
    }
    let tail = s.since(edge).unwrap();
    if edge == 10 {
        assert!(tail.is_empty());
    } else {
        assert!(matches!(
            tail,
            [Entry {
                action: Action::Interrupt,
                ..
            }]
        ));
    }
    let at = s.since(0).unwrap().len();
    for e in history {
        let retry = s.apply(&e.op, e.action.clone()).unwrap();
        assert!(!retry.fresh && !retry.permits_execution());
        assert_eq!(retry.sequence, e.sequence);
    }
    assert!(matches!(s.take_execution(), Err(Error::State)));
    let mut ui = Owner::default();
    let sends = Arc::new(AtomicUsize::new(0));
    assert!(matches!(
        run(&mut s, &mut p, &mut ui)
            .start("save", "draft", turn(Case::Exact, sends.clone()))
            .await,
        Ok(Start::Replayed(1))
    ));
    assert_eq!(
        (sends.load(SeqCst), ui.approved, p.entered.len()),
        (0, 0, 0)
    );
    assert_eq!(s.since(0).unwrap().len(), at);
    println!(
        "process exit after={edge} batches={} reopened_at={at} unresolved={} replay_sends=0 replay_effects=0",
        tool_batches.len(),
        edge == 4
    );
}

#[tokio::test]
async fn wrong_order_never_closes_the_current_offer() {
    let dir = directory();
    let mut s = Session::open(dir.path(), binding("ordered")).unwrap();
    let mut p = Notes::default();
    let mut ui = Owner::default();
    let calls = [call("first", 1), call("next", 2)];
    s.apply("begin", begin()).unwrap();
    s.apply("batch", batch(&p, &calls)).unwrap();
    ui.committed(&s.since(1).unwrap()[0]);
    assert!(matches!(
        run(&mut s, &mut p, &mut ui)
            .handle(&calls[1], &Cancellation::new())
            .await,
        Err(Failure::Policy)
    ));
    assert!(s.since(2).unwrap().is_empty());
    assert_eq!(s.state(), &State::Running);
    assert_eq!(ui.approved, 0);
    assert!(p.entered.is_empty());
    run(&mut s, &mut p, &mut ui)
        .handle(&calls[0], &Cancellation::new())
        .await
        .unwrap();
    assert_eq!(p.entered, ["first"]);
}
