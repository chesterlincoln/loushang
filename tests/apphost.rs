use loushang::apphost::*;

#[tokio::test]
async fn observer_cannot_mutate_and_takeover_invalidates_the_offer() {
    let (_dir, host) = fixture();
    let a = host.take_control().unwrap();
    let observer = host.observer();
    assert_eq!(observer.send("op", "edit"), Err(Error::Denied));
    assert_eq!(a.send("op", "edit"), Ok(true));
    wait(&observer, true).await;
    let view = observer.view(0).unwrap();
    let Phase::Pending(id) = view.phase else {
        panic!()
    };
    assert!(!view.owner);
    assert_eq!(observer.approve(id, true), Err(Error::Denied));
    assert_eq!(observer.cancel(), Err(Error::Denied));
    let b = host.take_control().unwrap();
    assert_eq!(a.approve(id, true), Err(Error::Denied));
    assert_eq!(a.send("old", "stale"), Err(Error::Denied));
    assert_eq!(a.cancel(), Err(Error::Denied));
    assert_eq!(b.send("early", "new"), Err(Error::Busy));
    assert_eq!(b.approve(id, true), Err(Error::Stale));
    wait(&b, false).await;
    let next = b.view(view.cursor).unwrap();
    assert!(!next.lines.is_empty());
    assert_eq!(next.lines.last().unwrap().sequence, next.cursor);
    assert!(next.lines.iter().any(|l| l.kind == "stop"));
    assert!(next.lines.iter().all(|l| l.sequence > view.cursor));
    assert!(next.preview.is_none());
    assert!(b.view(next.cursor + 1).is_err());
    host.shutdown().await.unwrap();
    assert_eq!(b.send("again", "hello"), Err(Error::Closed));
}
#[tokio::test]
async fn idempotent_inputs_and_refusal_are_not_reissued() {
    let (_dir, host) = fixture();
    let c = host.take_control().unwrap();
    assert!(c.send("first", "repair").unwrap());
    assert_eq!(c.send("second", "later"), Err(Error::Busy));
    assert!(!c.send("first", "repair").unwrap());
    assert_eq!(c.send("first", "other"), Err(Error::Conflict));
    wait(&c, true).await;
    let Phase::Pending(id) = c.view(0).unwrap().phase else {
        panic!()
    };
    assert!(c.approve(id, false).unwrap());
    wait(&c, false).await;
    let before = c.view(0).unwrap();
    assert_eq!(
        before.lines.iter().filter(|l| l.kind == "decision").count(),
        1
    );
    assert!(!c.approve(id, false).unwrap());
    assert_eq!(c.approve(id, true), Err(Error::Conflict));
    assert!(!c.send("first", "repair").unwrap());
    assert!(c.view(before.cursor).unwrap().lines.is_empty());
    assert!(c.send("second", "later").unwrap());
    wait(&c, true).await;
    let Phase::Pending(pending) = c.view(0).unwrap().phase else {
        panic!()
    };
    c.cancel().unwrap();
    assert_eq!(c.approve(pending, true), Err(Error::Stale));
    wait(&c, false).await;
    let cancelled = c.view(pending).unwrap();
    assert_eq!(cancelled.phase, Phase::Idle);
    assert_eq!(cancelled.lines.len(), 1);
    assert_eq!(cancelled.lines[0].kind, "stop");
    assert_eq!(cancelled.cursor, pending + 1);
    assert!(c.send("third", "retry").unwrap());
    host.shutdown().await.unwrap();
}

#[tokio::test]
async fn one_authorized_effect_despite_repeated_delivery() {
    let (_dir, host) = fixture();
    let c = host.take_control().unwrap();
    assert!(c.send("op", "please edit").unwrap());
    wait(&c, true).await;
    let Phase::Pending(id) = c.view(0).unwrap().phase else {
        panic!()
    };
    assert!(c.approve(id, true).unwrap());
    wait(&c, false).await;
    let cursor = c.view(0).unwrap().cursor;
    assert!(!c.approve(id, true).unwrap());
    assert!(!c.send("op", "please edit").unwrap());
    assert!(c.view(cursor).unwrap().lines.is_empty());
    let all = c.view(0).unwrap();
    assert_eq!(
        all.lines
            .iter()
            .filter(|l| l.kind == "decision" && l.text == "已批准")
            .count(),
        1
    );
    host.shutdown().await.unwrap();
}
use loushang::{
    agent::Failure,
    ai::{self, Cancellation, Tool, ToolCall},
    harness::{
        Binding, Session,
        governance::{Outcome, Product, Request, Turn},
    },
};
use serde_json::{Value, json};
use std::sync::Arc;
use std::{os::unix::fs::PermissionsExt, time::Duration};
use tokio::sync::Notify;
#[derive(Default)]
struct Gate {
    inspection: std::sync::Mutex<Option<std::sync::mpsc::Receiver<Request>>>,
    count: std::sync::atomic::AtomicUsize,
    started: Notify,
    release: Notify,
    finished: Notify,
}
struct Notes(Option<Arc<Gate>>);
#[async_trait::async_trait]
impl Product for Notes {
    fn instructions(&self) -> String {
        "Save".into()
    }
    fn revision(&self) -> String {
        "notes.v1".into()
    }
    fn tools(&self) -> Vec<Tool> {
        vec![Tool {
            name: "save".into(),
            description: "save".into(),
            parameters: json!({"type":"object"}),
        }]
    }
    fn inspect(&self, _: &ToolCall) -> Request {
        if let Some(gate) = &self.0
            && let Some(resume) = gate.inspection.lock().unwrap().take()
        {
            gate.started.notify_one();
            return resume.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        Request::Approval {
            summary: "save note".into(),
            version: "notes-v1".into(),
        }
    }
    async fn perform(
        &mut self,
        _: &ToolCall,
        _: &str,
        _: &Cancellation,
    ) -> Result<Outcome, Failure> {
        if let Some(g) = &self.0 {
            g.count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            g.started.notify_one();
            g.release.notified().await;
            g.finished.notify_one();
        }
        Ok(Outcome {
            failed: false,
            content: "saved".into(),
        })
    }
}
struct Model;
#[async_trait::async_trait]
impl ai::Adapter for Model {
    fn prepare(&self, r: ai::Request<'_>) -> Result<Value, ai::CallError> {
        Ok(match r.context.messages.last() {
            Some(ai::Message::Tool { content, .. }) => json!(content),
            _ => Value::Null,
        })
    }
    async fn send(&self, v: &Value, out: &ai::Output) -> Result<(), ai::CallError> {
        if let Some(text) = v.as_str() {
            out.emit(ai::Part::Text(text.into())).await?;
            out.emit(ai::Part::End(ai::Stop::Complete)).await
        } else {
            out.emit(ai::Part::ToolStart {
                index: 0,
                id: uuid::Uuid::new_v4().to_string(),
                name: "save".into(),
            })
            .await?;
            out.emit(ai::Part::Arguments {
                index: 0,
                fragment: "{}".into(),
            })
            .await?;
            out.emit(ai::Part::End(ai::Stop::ToolUse)).await
        }
    }
}
fn fixture() -> (tempfile::TempDir, App) {
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let app = open(dir.path());
    (dir, app)
}
fn open(dir: &std::path::Path) -> App {
    let (log, turn) = session_turn(dir);
    App::open(log, Notes(None), turn).unwrap()
}
fn session_turn(dir: &std::path::Path) -> (Session, Turn) {
    let model = ai::Catalog::builtin()
        .unwrap()
        .resolve("deepseek:deepseek-v4-pro")
        .unwrap()
        .clone();
    let log = Session::open(
        dir,
        Binding {
            session: "demo".into(),
            workspace: "notes".into(),
            product: "notes".into(),
            model: model.id().to_string(),
        },
    )
    .unwrap();
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(Model);
    (log, turn)
}
async fn wait(c: &Client, pending: bool) {
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let phase = c.view(0).unwrap().phase;
            if (pending && matches!(phase, Phase::Pending(_))) || (!pending && phase == Phase::Idle)
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn completed_operation_and_decision_survive_restart() {
    let (dir, host) = fixture();
    let client = host.take_control().unwrap();
    client.send("again", "save").unwrap();
    wait(&client, true).await;
    let Phase::Pending(n) = client.view(0).unwrap().phase else {
        panic!()
    };
    client.approve(n, true).unwrap();
    wait(&client, false).await;
    host.shutdown().await.unwrap();
    let reopened = open(dir.path());
    let owner = reopened.take_control().unwrap();
    assert!(!owner.send("again", "save").unwrap());
    assert!(!owner.approve(n, true).unwrap());
    let v = owner.view(0).unwrap();
    assert_eq!(
        v.lines
            .iter()
            .filter(|l| l.kind == "result" && l.text == "saved")
            .count(),
        1
    );
    assert_eq!(v.phase, Phase::Idle);
    reopened.shutdown().await.unwrap();
}

#[tokio::test]
async fn fault_blocks_new_work_and_shutdown_waits_for_lock_release() {
    let (dir, host) = fixture();
    let owner = host.take_control().unwrap();
    let path = dir.path().join("demo.json");
    let backup = dir.path().join("saved");
    std::fs::rename(&path, &backup).unwrap();
    std::fs::create_dir(&path).unwrap();
    owner.send("bad", "save").unwrap();
    tokio::time::timeout(Duration::from_secs(3), async {
        while owner.view(0).unwrap().phase != Phase::Fault {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(owner.send("other", "save"), Err(Error::Busy));
    assert_eq!(owner.resolve("retry"), Err(Error::Stale));
    host.shutdown().await.unwrap();
    std::fs::remove_dir(&path).unwrap();
    std::fs::rename(&backup, &path).unwrap();
    let next = open(dir.path());
    let c = next.take_control().unwrap();
    c.send("second", "save").unwrap();
    wait(&c, true).await;
    next.shutdown().await.unwrap();
    assert_eq!(c.cancel(), Err(Error::Closed));
    let recovered = open(dir.path());
    assert_eq!(recovered.observer().view(0).unwrap().phase, Phase::Idle);
    recovered.shutdown().await.unwrap();
}

#[tokio::test]
async fn unresolved_owner_can_annotate_once_but_cannot_certify_an_outcome() {
    use loushang::harness::Disposition::*;
    for (actual, label) in [
        (NotStarted, "未启动"),
        (Succeeded, "执行成功"),
        (Failed, "执行失败"),
        (Cancelled, "已取消"),
    ] {
        verify_settlement(actual, label).await;
    }
}

async fn verify_settlement(actual: loushang::harness::Disposition, label: &str) {
    use loushang::harness::Action;
    let (dir, host) = fixture();
    host.shutdown().await.unwrap();
    let model = ai::Catalog::builtin()
        .unwrap()
        .resolve("deepseek:deepseek-v4-pro")
        .unwrap()
        .clone();
    let mut s = Session::open(
        dir.path(),
        Binding {
            session: "demo".into(),
            workspace: "notes".into(),
            product: "notes".into(),
            model: model.id().to_string(),
        },
    )
    .unwrap();
    s.apply(
        "1",
        Action::Begin {
            prompt: "save".into(),
        },
    )
    .unwrap();
    s.apply(
        "2",
        Action::Assistant {
            text: "".into(),
            calls: vec!["save".into()],
        },
    )
    .unwrap();
    s.apply(
        "3",
        Action::Propose {
            call: "save".into(),
            summary: "note".into(),
            version: "v".into(),
            expires: 5,
        },
    )
    .unwrap();
    s.apply(
        "4",
        Action::Decide {
            proposal: 3,
            approve: true,
            version: "v".into(),
            now: 4,
        },
    )
    .unwrap();
    let binding = s.binding().clone();
    let executor = s.take_execution().unwrap();
    drop(s);
    let app = open(dir.path());
    let c = app.take_control().unwrap();
    assert_eq!(c.view(0).unwrap().phase, Phase::Unresolved);
    assert!(!c.approve(3, true).unwrap());
    assert_eq!(c.send("new", "work"), Err(Error::Busy));
    assert_eq!(app.observer().resolve("ok"), Err(Error::Denied));
    assert_eq!(c.resolve(""), Err(Error::Invalid));
    let replacement = app.take_control().unwrap();
    assert_eq!(c.resolve("late"), Err(Error::Denied));
    let c = replacement;
    assert!(!c.view(0).unwrap().note_recorded);
    c.resolve("checked").unwrap();
    assert_eq!(c.send("new", "work"), Err(Error::Busy));
    assert!(!c.approve(3, true).unwrap());
    assert_eq!(c.resolve("checked"), Err(Error::Stale));
    let v = c.view(0).unwrap();
    assert_eq!(v.phase, Phase::Unresolved);
    assert!(c.view(v.cursor).unwrap().note_recorded);
    assert_eq!(v.lines.iter().filter(|l| l.kind == "note").count(), 1);
    app.shutdown().await.unwrap();
    // A client that lost the acknowledgement must only discover the existing record.
    let app = open(dir.path());
    let c = app.take_control().unwrap();
    assert_eq!(c.resolve("checked"), Err(Error::Stale));
    assert_eq!(c.view(0).unwrap().phase, Phase::Unresolved);
    assert!(c.view(0).unwrap().note_recorded);
    assert_eq!(c.send("new", "work"), Err(Error::Busy));
    assert_eq!(
        c.view(0)
            .unwrap()
            .lines
            .iter()
            .filter(|l| l.kind == "note" && l.text == "checked")
            .count(),
        1
    );
    app.shutdown().await.unwrap();
    assert_eq!(c.resolve("old generation"), Err(Error::Closed));
    let mut s = Session::open(dir.path(), binding).unwrap();
    let proof = executor.confirm(actual);
    s.reconcile("original", &proof).unwrap();
    drop(s);
    let app = open(dir.path());
    let c = app.take_control().unwrap();
    let view = c.view(v.cursor).unwrap();
    assert_eq!(view.phase, Phase::Idle);
    assert!(!view.note_recorded);
    assert_eq!(view.lines.len(), 1);
    assert_eq!(view.lines[0].kind, "settled");
    assert_eq!(
        view.lines[0].text,
        format!("执行方确认审批 #4 的任务{label}")
    );
    assert_eq!(view.work.stage, loushang::harness::work::Stage::Open);
    assert_eq!(c.resolve("late"), Err(Error::Stale));
    app.shutdown().await.unwrap();
}

#[tokio::test]
async fn explicit_shutdown_and_drop_keep_session_locked_through_cleanup() {
    for (explicit, guarded) in [(true, false), (false, false), (true, true), (false, true)] {
        let (dir, first) = fixture();
        first.shutdown().await.unwrap();
        let model = ai::Catalog::builtin()
            .unwrap()
            .resolve("deepseek:deepseek-v4-pro")
            .unwrap()
            .clone();
        let b = Binding {
            session: "gate".into(),
            workspace: "notes".into(),
            product: "notes".into(),
            model: model.id().to_string(),
        };
        let enter = || Session::open(dir.path(), b.clone());
        let gate = Arc::new(Gate::default());
        let mut turn = Turn::new(model);
        turn.options = ai::CallOptions::with_adapter(Model);
        let product = Notes(Some(gate.clone()));
        let grant = Arc::new(());
        let app = if guarded {
            let bound = grant.clone();
            App::open_guarded(enter().unwrap(), product, turn, move || {
                Arc::strong_count(&bound) > 1
            })
        } else {
            App::open(enter().unwrap(), product, turn)
        }
        .unwrap();
        let c = app.take_control().unwrap();
        c.send("one", "save").unwrap();
        wait(&c, true).await;
        let Phase::Pending(n) = c.view(0).unwrap().phase else {
            panic!()
        };
        c.approve(n, true).unwrap();
        tokio::time::timeout(Duration::from_secs(2), gate.started.notified())
            .await
            .unwrap();
        let task = start_shutdown(app, &c, explicit, guarded).await;
        assert!(matches!(enter(), Err(loushang::harness::Error::Busy)));
        gate.release.notify_one();
        tokio::time::timeout(Duration::from_secs(2), gate.finished.notified())
            .await
            .unwrap();
        if let Some(t) = task {
            t.await.unwrap().unwrap()
        }
        wait_for_reopen(enter, &grant, guarded, explicit).await;
    }
}

async fn start_shutdown(
    app: App,
    c: &Client,
    explicit: bool,
    guarded: bool,
) -> Option<tokio::task::JoinHandle<Result<(), Error>>> {
    let task = if explicit {
        Some(tokio::spawn(app.shutdown()))
    } else {
        drop(app);
        None
    };
    // Observe the close itself, not a guessed number of executor turns.
    tokio::time::timeout(Duration::from_secs(2), async {
        while c.verify_control() != Err(Error::Closed) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    if let Some(t) = &task {
        assert!(!t.is_finished())
    }
    if guarded {
        assert!(matches!(c.view(0), Err(Error::Closed)));
    } else {
        assert!(!c.view(0).unwrap().owner);
    }
    assert_eq!(c.send("two", "save"), Err(Error::Closed));
    task
}

async fn wait_for_reopen(
    enter: impl Fn() -> Result<Session, loushang::harness::Error>,
    grant: &Arc<()>,
    guarded: bool,
    explicit: bool,
) {
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            match enter() {
                Ok(s) => {
                    assert_eq!(
                        s.state(),
                        &loushang::harness::State::Idle,
                        "guarded={guarded}, explicit={explicit}"
                    );
                    assert_eq!(Arc::strong_count(grant), 1);
                    break;
                }
                Err(loushang::harness::Error::Busy) => tokio::task::yield_now().await,
                Err(e) => panic!("{e:?}"),
            }
        }
    })
    .await
    .unwrap();
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_delivery_has_one_effect() {
    let (dir, host) = fixture();
    host.shutdown().await.unwrap();
    let model = ai::Catalog::builtin()
        .unwrap()
        .resolve("deepseek:deepseek-v4-pro")
        .unwrap()
        .clone();
    let session = Session::open(
        dir.path(),
        Binding {
            session: "demo".into(),
            workspace: "notes".into(),
            product: "notes".into(),
            model: model.id().to_string(),
        },
    )
    .unwrap();
    let gate = Arc::new(Gate::default());
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(Model);
    let app = App::open(session, Notes(Some(gate.clone())), turn).unwrap();
    let c = app.take_control().unwrap();
    let send = || {
        let a = c.clone();
        tokio::spawn(async move { a.send("race", "save").unwrap() })
    };
    let (a, b) = tokio::join!(send(), send());
    let mut accepted: [bool; 2] = [a.unwrap(), b.unwrap()];
    accepted.sort();
    assert_eq!(accepted, [false, true]);
    wait(&c, true).await;
    let Phase::Pending(n) = c.view(0).unwrap().phase else {
        panic!()
    };
    let approve = || {
        let a = c.clone();
        tokio::spawn(async move { a.approve(n, true).unwrap() })
    };
    let (a, b) = tokio::join!(approve(), approve());
    let mut accepted: [bool; 2] = [a.unwrap(), b.unwrap()];
    accepted.sort();
    assert_eq!(accepted, [false, true]);
    tokio::time::timeout(Duration::from_secs(2), gate.started.notified())
        .await
        .unwrap();
    assert!(!c.send("race", "save").unwrap());
    assert!(!c.approve(n, true).unwrap());
    gate.release.notify_one();
    wait(&c, false).await;
    app.shutdown().await.unwrap();
    let app = open(dir.path());
    let c = app.take_control().unwrap();
    assert!(!c.send("race", "save").unwrap());
    assert!(!c.approve(n, true).unwrap());
    let v = c.view(0).unwrap();
    for kind in ["decision", "result"] {
        assert_eq!(v.lines.iter().filter(|l| l.kind == kind).count(), 1)
    }
    assert_eq!(gate.count.load(std::sync::atomic::Ordering::SeqCst), 1);
    app.shutdown().await.unwrap();
}

#[tokio::test]
async fn reopening_projects_the_title_as_metadata_without_accepting_input() {
    let (dir, host) = fixture();
    host.shutdown().await.unwrap();
    let index = loushang::harness::SessionDirectory::scan(dir.path()).unwrap();
    let original = index.summary("demo").unwrap();
    let mut session = Session::open(dir.path(), original.binding().clone()).unwrap();
    let receipt = session
        .rename("name/1", original.revision(), "  <笔记>  ")
        .unwrap();
    drop(session);
    let reopened = open(dir.path());
    let observer = reopened.observer();
    let view = observer.view(original.revision()).unwrap();
    assert_eq!(view.phase, Phase::Idle);
    assert_eq!(view.cursor, receipt.sequence);
    assert_eq!(view.lines.len(), 1);
    assert_eq!(view.lines[0].kind, "title");
    assert_eq!(view.lines[0].text, "<笔记>");
    assert!(view.preview.is_none());
    assert!(observer.view(receipt.sequence).unwrap().lines.is_empty());
    reopened.shutdown().await.unwrap();
}

#[tokio::test]
async fn interaction_end_tracks_the_writer_without_replaying_the_turn() {
    let (_dir, host) = fixture();
    assert_eq!(host.observer().interaction_end(1), Err(Error::Denied));
    let first = host.take_control().unwrap();
    assert_eq!(first.interaction_end(0), Ok(InteractionEnd::Ready));
    let client = host.take_control().unwrap();
    assert_eq!(first.interaction_end(0), Err(Error::Denied));
    assert_eq!(client.interaction_end(1), Err(Error::Invalid));
    client.send("one", "please edit").unwrap();
    wait(&client, true).await;
    let Phase::Pending(id) = client.view(0).unwrap().phase else {
        panic!()
    };
    assert_eq!(client.interaction_end(id), Ok(InteractionEnd::Incomplete));
    client.approve(id, true).unwrap();
    wait(&client, false).await;
    let after = client.view(0).unwrap();
    assert_eq!(after.status, "本轮已结束");
    for cursor in [0, after.cursor] {
        assert_eq!(client.interaction_end(cursor), Ok(InteractionEnd::Finished));
    }
    assert!(client.view(after.cursor).unwrap().lines.is_empty());
    client.send("two", "retry").unwrap();
    wait(&client, true).await;
    client.cancel().unwrap();
    wait(&client, false).await;
    assert_eq!(client.interaction_end(0), Ok(InteractionEnd::Incomplete));
    host.shutdown().await.unwrap();
    assert_eq!(first.interaction_end(1), Err(Error::Closed));
    assert_eq!(client.interaction_end(0), Err(Error::Closed));
}

struct Projection {
    stage: std::sync::Arc<std::sync::Mutex<loushang::harness::work::Stage>>,
    revoke: std::sync::Arc<std::sync::atomic::AtomicBool>,
    roots: loushang::hosting::WorkspaceRoots,
}

#[async_trait::async_trait]
impl Product for Projection {
    fn instructions(&self) -> String {
        String::new()
    }
    fn revision(&self) -> String {
        "one".into()
    }
    fn tools(&self) -> Vec<Tool> {
        vec![]
    }
    fn inspect(&self, _: &ToolCall) -> Request {
        panic!("unexpected inspection")
    }
    async fn perform(
        &mut self,
        _: &ToolCall,
        _: &str,
        _: &Cancellation,
    ) -> Result<Outcome, Failure> {
        panic!("unexpected execution")
    }
    fn work(&self, _: &Session) -> loushang::harness::work::Work {
        if self.revoke.load(std::sync::atomic::Ordering::SeqCst) {
            self.roots.revoke()
        }
        loushang::harness::work::Work {
            stage: *self.stage.lock().unwrap(),
            ..Default::default()
        }
    }
}

#[tokio::test]
async fn closing_a_bound_session_releases_roots_even_with_old_clients() {
    use loushang::{
        harness::{SessionDirectory, work::Stage},
        hosting::WorkspaceRoots,
    };
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("project");
    let state = temp.path().join("state");
    std::fs::create_dir(&project).unwrap();
    let roots = WorkspaceRoots::initialize(&project, &state, &[]).unwrap();
    let lease = roots.state_dir().unwrap();
    let dir = SessionDirectory::scan_checked(&state, |file| lease.confirm(file).is_ok()).unwrap();
    let model = ai::Catalog::builtin()
        .unwrap()
        .resolve("deepseek:deepseek-v4-pro")
        .unwrap()
        .clone();
    let log = dir
        .create(Binding {
            session: "review".into(),
            workspace: "demo".into(),
            product: "probe".into(),
            model: model.id().to_string(),
        })
        .unwrap();
    drop(dir);
    let stage = Arc::new(std::sync::Mutex::new(Stage::Open));
    let revoke = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let product = Projection {
        stage: stage.clone(),
        revoke: revoke.clone(),
        roots: roots.clone(),
    };
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(Model);
    let host = App::open_guarded(log, product, turn, {
        let roots = roots.clone();
        move || roots.verify().is_ok()
    })
    .unwrap();
    let observer = host.observer();
    let c = host.take_control().unwrap();
    for (value, end) in [
        (Stage::Open, InteractionEnd::Ready),
        (Stage::Changed, InteractionEnd::Incomplete),
        (Stage::Verified, InteractionEnd::Ready),
        (Stage::Stale, InteractionEnd::Incomplete),
    ] {
        *stage.lock().unwrap() = value;
        assert_eq!(c.interaction_end(0), Ok(end));
    }
    revoke.store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(c.interaction_end(0), Err(Error::Denied));
    assert_eq!(c.interaction_end(1), Err(Error::Denied));
    host.shutdown().await.unwrap();
    drop(lease);
    assert!(
        roots.try_release().is_ok(),
        "stale clients retained root ownership"
    );
    assert_eq!(c.interaction_end(0), Err(Error::Closed));
    assert!(observer.view(0).is_err());
}

#[test]
fn guarded_open_checks_both_sides_of_initial_read() {
    use std::cell::Cell;
    let (dir, original) = fixture();
    drop(original);
    let (log, mut turn) = session_turn(dir.path());
    turn.model = ai::Catalog::builtin()
        .unwrap()
        .resolve("deepseek/deepseek-flash")
        .unwrap()
        .clone();
    assert!(matches!(
        App::open_guarded(log, Notes(None), turn, || false),
        Err(Error::Denied)
    ));
    let (log, turn) = session_turn(dir.path());
    let once = Cell::new(true);
    assert!(matches!(
        App::open_guarded(log, Notes(None), turn, move || once.replace(false)),
        Err(Error::Denied)
    ));
    let (log, turn) = session_turn(dir.path());
    let active = Arc::new(());
    let lease = Arc::downgrade(&active);
    let app = App::open_guarded(log, Notes(None), turn, move || lease.upgrade().is_some()).unwrap();
    let writer = app.take_control().unwrap();
    assert_eq!(writer.verify_control(), Ok(()));
    drop(active);
    assert_eq!(writer.verify_control(), Err(Error::Denied));
    drop(app);
    assert_eq!(writer.verify_control(), Err(Error::Closed));
}

#[tokio::test]
async fn guarded_rejection_survives_retry_and_still_allows_owner_to_stop() {
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    let (dir, original) = fixture();
    assert_eq!(
        original.take_control().unwrap().verify_control(),
        Err(Error::Denied)
    );
    original.shutdown().await.unwrap();
    let (log, turn) = session_turn(dir.path());
    let active = Arc::new(AtomicBool::new(true));
    let app = App::open_guarded(log, Notes(None), turn, {
        let active = active.clone();
        move || active.load(SeqCst)
    })
    .unwrap();
    let former = app.take_control().unwrap();
    let writer = app.take_control().unwrap();
    let reader = app.observer();
    assert_eq!(former.verify_control(), Err(Error::Denied));
    assert_eq!(reader.verify_control(), Err(Error::Denied));
    assert_eq!(writer.send("req", "edit"), Ok(true));
    wait(&reader, true).await;
    let Phase::Pending(seq) = reader.view(0).unwrap().phase else {
        panic!("missing approval")
    };
    active.store(false, SeqCst);
    assert_eq!(writer.send("req", "edit"), Err(Error::Denied));
    active.store(true, SeqCst);
    assert_eq!(writer.approve(seq, true), Err(Error::Denied));
    assert_eq!(writer.resolve("note"), Err(Error::Denied));
    assert_eq!(writer.interaction_end(u64::MAX), Err(Error::Denied));
    assert!(matches!(reader.view(0), Err(Error::Denied)));
    assert!(matches!(app.take_control(), Err(Error::Denied)));
    assert_eq!(former.cancel(), Err(Error::Denied));
    assert_eq!(reader.cancel(), Err(Error::Denied));
    assert_eq!(writer.cancel(), Ok(()));
    app.shutdown().await.unwrap();
    assert_eq!(writer.verify_control(), Err(Error::Closed));
    assert!(matches!(reader.view(0), Err(Error::Closed)));
    assert_eq!(Arc::strong_count(&active), 1);
}

#[tokio::test]
async fn losing_the_grant_mid_effect_preserves_the_intent_for_reconciliation() {
    use std::sync::atomic::Ordering::SeqCst;
    let (dir, first) = fixture();
    first.shutdown().await.unwrap();
    let (log, turn) = session_turn(dir.path());
    let binding = log.binding().clone();
    let gate = Arc::new(Gate::default());
    let grant = Arc::new(());
    let lease = Arc::downgrade(&grant);
    let app = App::open_guarded(log, Notes(Some(gate.clone())), turn, move || {
        lease.upgrade().is_some()
    })
    .unwrap();
    let writer = app.take_control().unwrap();
    writer.send("save-once", "save").unwrap();
    wait(&writer, true).await;
    let Phase::Pending(seq) = writer.view(0).unwrap().phase else {
        panic!("missing proposal")
    };
    writer.approve(seq, true).unwrap();
    tokio::time::timeout(Duration::from_secs(2), gate.started.notified())
        .await
        .unwrap();
    drop(grant);
    assert_eq!(writer.approve(seq, true), Err(Error::Denied));
    gate.release.notify_one();
    tokio::time::timeout(Duration::from_secs(2), app.shutdown())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(gate.count.load(SeqCst), 1);
    let reopened = Session::open(dir.path(), binding).unwrap();
    assert!(matches!(
        reopened.state(),
        loushang::harness::State::Unresolved(_)
    ));
    let entries = reopened.since(0).unwrap();
    assert!(
        !entries
            .iter()
            .any(|entry| matches!(entry.action, loushang::harness::Action::Result { .. }))
    );
}

#[test]
fn guarded_open_never_inherits_an_implicit_transport_or_unchecked_trace() {
    let (dir, unbound) = fixture();
    drop(unbound);
    for trace in [false, true] {
        let (log, mut turn) = session_turn(dir.path());
        if trace {
            turn.options.trace = Some(tokio::sync::mpsc::channel(1).0);
        } else {
            turn.options.adapter = None;
        }
        assert!(matches!(
            App::open_guarded(log, Notes(None), turn, || true),
            Err(Error::Denied)
        ));
    }
    let (log, mut turn) = session_turn(dir.path());
    turn.options.adapter = None;
    turn.options.trace = Some(tokio::sync::mpsc::channel(1).0);
    let old = App::open(log, Notes(None), turn).unwrap();
    assert_eq!(
        old.take_control().unwrap().verify_control(),
        Err(Error::Denied)
    );
}

#[path = "apphost/sampling.rs"]
mod sampling;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dropping_the_transport_can_query_the_closed_service() {
    use std::sync::OnceLock;
    struct OnRelease {
        owner: Arc<OnceLock<Client>>,
        done: std::sync::mpsc::Sender<Result<(), Error>>,
    }
    impl Drop for OnRelease {
        fn drop(&mut self) {
            if let Some(owner) = self.owner.get().cloned() {
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let _ = tx.send(owner.verify_control());
                });
                let _ = self.done.send(
                    rx.recv_timeout(Duration::from_secs(2))
                        .unwrap_or(Err(Error::Unavailable)),
                );
            }
        }
    }
    #[async_trait::async_trait]
    impl ai::Adapter for OnRelease {
        fn prepare(&self, _: ai::Request<'_>) -> Result<Value, ai::CallError> {
            unreachable!()
        }
        async fn send(&self, _: &Value, _: &ai::Output) -> Result<(), ai::CallError> {
            unreachable!()
        }
    }

    for explicit in [true, false] {
        let (dir, first) = fixture();
        drop(first);
        let (session, mut turn) = session_turn(dir.path());
        let owner = Arc::new(OnceLock::new());
        let (done, rx) = std::sync::mpsc::channel();
        turn.options = ai::CallOptions::with_adapter(OnRelease {
            owner: owner.clone(),
            done,
        });
        let app = App::open_guarded(session, Notes(None), turn, || true).unwrap();
        assert!(owner.set(app.take_control().unwrap()).is_ok());
        if explicit {
            app.shutdown().await.unwrap()
        } else {
            drop(app)
        }
        assert_eq!(rx.try_recv().unwrap(), Err(Error::Closed));
    }
}

#[tokio::test]
async fn replay_distinguishes_reads_from_denials_after_an_interruption() {
    use loushang::harness::Action;
    let (dir, host) = fixture();
    host.shutdown().await.unwrap();
    let (mut log, _) = session_turn(dir.path());
    log.apply(
        "start",
        Action::Begin {
            prompt: "check notes".into(),
        },
    )
    .unwrap();
    log.apply(
        "pair",
        Action::Assistant {
            text: String::new(),
            calls: vec!["first".into(), "second".into()],
        },
    )
    .unwrap();
    for (id, failed) in [("first", false), ("second", true)] {
        log.apply(
            id,
            Action::Observe {
                call: id.into(),
                content: "same content".into(),
                failed,
            },
        )
        .unwrap();
    }
    log.apply("stop", Action::Interrupt).unwrap();
    drop(log);
    let app = open(dir.path());
    let page = app.observer().view(1).unwrap();
    let rows: Vec<_> = page
        .lines
        .iter()
        .map(|row| (row.sequence, row.kind.as_str(), row.text.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            (2, "assistant", "请求使用 2 项工具"),
            (3, "read", "same content"),
            (4, "denied", "same content"),
            (5, "stop", "上次运行中断"),
        ]
    );
    assert!(app.observer().view(page.cursor).unwrap().lines.is_empty());
    app.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn takeover_during_inspection_only_admits_the_new_writers_proposal() {
    interrupt_inspection(Request::Approval {
        summary: "do not publish".into(),
        version: "notes-v1".into(),
    })
    .await;
    interrupt_inspection(Request::Observed(Outcome {
        content: "do not publish".into(),
        failed: false,
    }))
    .await;
}

async fn interrupt_inspection(request: Request) {
    let (dir, first) = fixture();
    drop(first);
    let (session, turn) = session_turn(dir.path());
    let (resume, paused) = std::sync::mpsc::channel();
    let gate = Arc::new(Gate::default());
    *gate.inspection.lock().unwrap() = Some(paused);
    let app = App::open_guarded(session, Notes(Some(gate.clone())), turn, || true).unwrap();
    let old = app.take_control().unwrap();
    assert_eq!(old.send("first", "review"), Ok(true));
    tokio::time::timeout(Duration::from_secs(3), gate.started.notified())
        .await
        .unwrap();
    let before = old.view(0).unwrap().cursor;
    let owner = app.take_control().unwrap();
    assert!(resume.send(request).is_ok());
    wait(&owner, false).await;
    let stopped = owner.view(before).unwrap();
    assert_eq!(old.verify_control(), Err(Error::Denied));
    assert!(stopped.preview.is_none());
    fn kinds(v: &View) -> Vec<&str> {
        v.lines.iter().map(|l| l.kind.as_str()).collect()
    }
    assert_eq!(kinds(&stopped), ["stop"]);
    assert_eq!(owner.send("second", "start again"), Ok(true));
    wait(&owner, true).await;
    let next = owner.view(stopped.cursor).unwrap();
    let Phase::Pending(id) = next.phase else {
        panic!()
    };
    assert_eq!(owner.approve(id, false), Ok(true));
    wait(&owner, false).await;
    assert_eq!(gate.count.load(std::sync::atomic::Ordering::SeqCst), 0);
    app.shutdown().await.unwrap();

    let (log, turn) = session_turn(dir.path());
    let reopened = App::open_guarded(log, Notes(None), turn, || true).unwrap();
    let view = reopened.observer().view(before).unwrap();
    assert_eq!(
        kinds(&view),
        [
            "stop",
            "user",
            "assistant",
            "proposal",
            "decision",
            "assistant",
            "finish"
        ]
    );
    reopened.shutdown().await.unwrap();
}

#[path = "apphost/recovery.rs"]
mod recovery;

#[test]
fn guarded_service_rechecks_pairing_after_access_and_transport() {
    let (dir, first) = fixture();
    drop(first);
    let (log, mut turn) = session_turn(dir.path());
    let binding = log.binding().clone();
    assert_eq!(App::check_pairing(&turn), Ok(()));
    turn.options.pairing = ai::Pairing::DropUnpaired;
    let open =
        |session, turn, active| App::open_guarded(session, Notes(None), turn, move || active).err();
    assert_eq!(open(log, turn.clone(), false), Some(Error::Denied));
    let reopen = || Session::open(dir.path(), binding.clone()).unwrap();
    let mut implicit = turn.clone();
    implicit.options.adapter = None;
    assert_eq!(open(reopen(), implicit, true), Some(Error::Denied));
    assert_eq!(
        open(reopen(), turn, true),
        Some(Error::StrictPairingRequired)
    );
    assert!(reopen().since(0).unwrap().is_empty());
}
