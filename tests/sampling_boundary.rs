use loushang::{
    agent::{Exit, Failure},
    ai::{self, Cancellation, ToolCall},
    harness::{Action, Binding, Entry, Session, State, governance::*},
};
use serde_json::Value;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
struct Tutor;
#[async_trait::async_trait]
impl Product for Tutor {
    fn revision(&self) -> String {
        "tutor-v1".into()
    }
    fn instructions(&self) -> String {
        "translate".into()
    }
    fn tools(&self) -> Vec<ai::Tool> {
        vec![]
    }
    fn inspect(&self, _: &ToolCall) -> Request {
        panic!("no tools")
    }
    async fn perform(
        &mut self,
        _: &ToolCall,
        _: &str,
        _: &Cancellation,
    ) -> Result<Outcome, Failure> {
        panic!("no tools")
    }
}
struct Ui(Option<PathBuf>);
#[async_trait::async_trait]
impl Interaction for Ui {
    fn committed(&mut self, e: &Entry) {
        if matches!(e.action, Action::Begin { .. })
            && let Some(p) = self.0.take()
        {
            fs::rename(&p, p.with_extension("old")).unwrap();
            fs::create_dir(&p).unwrap();
        }
    }
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        panic!("no approvals")
    }
}
struct Echo;
#[async_trait::async_trait]
impl ai::Adapter for Echo {
    fn prepare(&self, _: ai::Request<'_>) -> Result<Value, ai::CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &ai::Output) -> Result<(), ai::CallError> {
        out.emit(ai::Part::Text("hola".into())).await?;
        out.emit(ai::Part::End(ai::Stop::Complete)).await
    }
}
#[derive(Default)]
struct Count(AtomicUsize);
#[async_trait::async_trait]
impl ai::Recorder for Count {
    async fn record(&self, _: ai::Prepared<'_>) -> Result<(), ai::CallError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}
#[derive(Default)]
struct Factory(usize, Arc<Count>);
impl Recording for Factory {
    fn bind(&mut self, _: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure> {
        self.0 += 1;
        Ok(self.1.clone())
    }
}
fn setup() -> (tempfile::TempDir, Session, Turn) {
    let temp = tempfile::tempdir().unwrap();
    let p = temp.path().join("root");
    fs::create_dir(&p).unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o700)).unwrap();
    let catalog = ai::Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    let session = Session::open(
        p,
        Binding {
            session: "es".into(),
            product: "tutor".into(),
            workspace: "school".into(),
            model: model.id().to_string(),
        },
    )
    .unwrap();
    let mut turn = Turn::new(model.clone());
    turn.options = ai::CallOptions::with_adapter(Echo);
    (temp, session, turn)
}
fn run<'a>(s: &'a mut Session, ui: &'a mut Ui, product: &'a mut Tutor) -> Run<'a> {
    Run {
        session: s,
        product,
        ui,
        approval_timeout: Duration::from_secs(5),
    }
}
#[tokio::test]
async fn two_policies_are_rejected_before_admission_and_even_on_replay() {
    let (_dir, mut session, mut turn) = setup();
    let old = Arc::new(Count::default());
    turn.options.recorder = Some(old.clone());
    let mut factory = Factory::default();
    let mut ui = Ui(None);
    let mut tutor = Tutor;
    let mut r = run(&mut session, &mut ui, &mut tutor);
    assert!(matches!(
        r.start_recorded("op", "hello", turn.clone(), &mut factory)
            .await,
        Err(Failure::Policy)
    ));
    assert!(r.session.since(0).unwrap().is_empty());
    let Start::Finished(report) = r.start("op", "hello", turn.clone()).await.unwrap() else {
        panic!()
    };
    assert_eq!(report.exit, Exit::Complete);
    assert!(matches!(
        r.start_recorded("op", "hello", turn, &mut factory).await,
        Err(Failure::Policy)
    ));
    assert_eq!(old.0.load(Ordering::SeqCst), 1);
    assert_eq!(factory.0, 0);
}
#[tokio::test]
async fn model_preflight_after_binding_has_no_prepared_attempt() {
    let (_dir, mut session, mut turn) = setup();
    turn.options.max_attempts = 0;
    let mut factory = Factory::default();
    let mut ui = Ui(None);
    let Start::Finished(report) = run(&mut session, &mut ui, &mut Tutor)
        .start_recorded("op", "hello", turn, &mut factory)
        .await
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(
        report.exit,
        Exit::Failed(Failure::Model(ai::CallError::InvalidInput))
    );
    assert_eq!(factory.0, 1);
    assert_eq!(factory.1.0.load(Ordering::SeqCst), 0);
    assert_eq!(session.state(), &State::Idle);
}
#[tokio::test]
async fn cancellation_before_preparation_never_binds() {
    let (_dir, mut session, turn) = setup();
    turn.options.cancellation.cancel();
    let mut factory = Factory::default();
    let mut ui = Ui(None);
    let Start::Finished(report) = run(&mut session, &mut ui, &mut Tutor)
        .start_recorded("op", "hello", turn, &mut factory)
        .await
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(report.exit, Exit::Failed(Failure::Cancelled));
    assert_eq!(factory.0, 0);
    assert_eq!(session.state(), &State::Idle);
}
#[tokio::test]
async fn writer_replaced_after_begin_never_enters_recording_or_transport() {
    let (dir, mut session, mut turn) = setup();
    let adapter = Arc::new(CountSend(Arc::default(), Arc::default()));
    turn.options.adapter = Some(adapter.clone());
    let mut ui = Ui(Some(dir.path().join("root")));
    let mut factory = Factory::default();
    let result = run(&mut session, &mut ui, &mut Tutor)
        .start_recorded("op", "hello", turn, &mut factory)
        .await;
    assert!(matches!(result, Err(Failure::Storage)));
    assert_eq!(factory.0, 0);
    assert_eq!(adapter.0.load(Ordering::SeqCst), 0);
    assert_eq!(adapter.1.load(Ordering::SeqCst), 0);
    assert_eq!(fs::read_dir(dir.path().join("root")).unwrap().count(), 0);
}

struct CancelAfterRecord {
    cancel: Cancellation,
    commits: Arc<AtomicUsize>,
}
#[async_trait::async_trait]
impl ai::Recorder for CancelAfterRecord {
    async fn record(&self, _: ai::Prepared<'_>) -> Result<(), ai::CallError> {
        self.commits.fetch_add(1, Ordering::SeqCst);
        self.cancel.cancel();
        Ok(())
    }
}
struct Bind(Arc<CancelAfterRecord>);
impl Recording for Bind {
    fn bind(&mut self, _: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure> {
        Ok(self.0.clone())
    }
}
struct CountSend(Arc<AtomicUsize>, Arc<AtomicUsize>);
#[async_trait::async_trait]
impl ai::Adapter for CountSend {
    fn prepare(&self, _: ai::Request<'_>) -> Result<Value, ai::CallError> {
        self.1.fetch_add(1, Ordering::SeqCst);
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, _: &ai::Output) -> Result<(), ai::CallError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Err(ai::CallError::Unavailable)
    }
}

#[tokio::test(flavor = "current_thread")]
async fn cancellation_at_record_commit_prevents_transport_in_the_same_poll() {
    for factory in [true, false] {
        let (_dir, mut session, mut turn) = setup();
        let sent = Arc::new(AtomicUsize::new(0));
        let commits = Arc::new(AtomicUsize::new(0));
        let prepared = Arc::new(AtomicUsize::new(0));
        turn.options.max_attempts = 3;
        turn.options.adapter = Some(Arc::new(CountSend(sent.clone(), prepared.clone())));
        let audit = Arc::new(CancelAfterRecord {
            cancel: turn.options.cancellation.clone(),
            commits: commits.clone(),
        });
        let mut tutor = Tutor;
        let mut ui = Ui(None);
        let mut host = run(&mut session, &mut ui, &mut tutor);
        let result = if factory {
            host.start_recorded("op", "hello", turn, &mut Bind(audit))
                .await
        } else {
            turn.options.recorder = Some(audit);
            host.start("op", "hello", turn).await
        };
        let Start::Finished(report) = result.unwrap() else {
            panic!()
        };
        assert_eq!(prepared.load(Ordering::SeqCst), 1);
        assert_eq!(commits.load(Ordering::SeqCst), 1);
        assert_eq!(sent.load(Ordering::SeqCst), 0, "factory={factory}");
        assert_eq!(report.exit, Exit::Failed(Failure::Cancelled));
        assert_eq!(session.state(), &State::Idle);
    }
}

#[tokio::test]
async fn cancellation_during_binding_prevents_preparation() {
    struct Stop(Cancellation);
    impl Recording for Stop {
        fn bind(&mut self, _: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure> {
            self.0.cancel();
            Ok(Arc::new(Count::default()))
        }
    }
    let (_dir, mut session, mut turn) = setup();
    let mut factory = Stop(turn.options.cancellation.clone());
    let adapter = Arc::new(CountSend(Arc::default(), Arc::default()));
    turn.options.adapter = Some(adapter.clone());
    let Start::Finished(r) = run(&mut session, &mut Ui(None), &mut Tutor)
        .start_recorded("op", "hello", turn, &mut factory)
        .await
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(r.exit, Exit::Failed(Failure::Cancelled));
    assert_eq!(r.turns, 0);
    assert_eq!(adapter.0.load(Ordering::SeqCst), 0);
    assert_eq!(adapter.1.load(Ordering::SeqCst), 0);
    assert_eq!(session.state(), &State::Idle);
}

struct Changed {
    tools: bool,
    reads: AtomicUsize,
}
#[async_trait::async_trait]
impl Product for Changed {
    fn instructions(&self) -> String {
        "translate".into()
    }
    fn revision(&self) -> String {
        if !self.tools && self.reads.fetch_add(1, Ordering::SeqCst) > 0 {
            "changed".into()
        } else {
            "v1".into()
        }
    }
    fn tools(&self) -> Vec<ai::Tool> {
        if self.tools && self.reads.fetch_add(1, Ordering::SeqCst) > 0 {
            vec![ai::Tool {
                name: "lookup".into(),
                description: "read".into(),
                parameters: serde_json::json!({"type":"object"}),
            }]
        } else {
            vec![]
        }
    }
    fn inspect(&self, _: &ToolCall) -> Request {
        panic!("unexpected tool")
    }
    async fn perform(
        &mut self,
        _: &ToolCall,
        _: &str,
        _: &Cancellation,
    ) -> Result<Outcome, Failure> {
        panic!("unexpected tool")
    }
}
#[tokio::test]
async fn assembly_drift_never_reaches_factory() {
    for tools in [false, true] {
        let (_dir, mut session, mut turn) = setup();
        let mut ui = Ui(None);
        let mut factory = Factory::default();
        let adapter = Arc::new(CountSend(Arc::default(), Arc::default()));
        turn.options.adapter = Some(adapter.clone());
        let mut changed = Changed {
            tools,
            reads: AtomicUsize::new(0),
        };
        let mut host = Run {
            session: &mut session,
            product: &mut changed,
            ui: &mut ui,
            approval_timeout: Duration::from_secs(5),
        };
        let Start::Finished(r) = host
            .start_recorded("op", "hello", turn, &mut factory)
            .await
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(r.exit, Exit::Failed(Failure::Policy));
        assert_eq!(r.turns, 0);
        assert_eq!(factory.0, 0);
        assert_eq!(adapter.0.load(Ordering::SeqCst), 0);
        assert_eq!(adapter.1.load(Ordering::SeqCst), 0);
        assert_eq!(session.state(), &State::Idle);
    }
}
