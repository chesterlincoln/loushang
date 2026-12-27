//! A private executor reports to its original supervisor independently of App.
use super::*;
use loushang::{
    harness::{
        Action, Confirmation, Disposition, Entry, Error as LogError, Execution, SessionDirectory,
        State, governance::call_key,
    },
    hosting::WorkspaceRoots,
};
use std::{fs, io::Write, path::PathBuf, sync::atomic::Ordering::SeqCst};
use tokio::{sync::mpsc, time::timeout};

const LIMIT: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, PartialEq)]
enum Scenario {
    Online,
    Shutdown { revoke: bool },
    Unknown,
}

#[derive(Debug, PartialEq)]
enum Record {
    Started(String),
    SavedAndCleaned(String),
}

struct Executor {
    records: mpsc::Sender<Record>,
    release: Arc<Notify>,
    roots: WorkspaceRoots,
    scenario: Scenario,
}

#[async_trait::async_trait]
impl Product for Executor {
    fn instructions(&self) -> String {
        Notes(None).instructions()
    }
    fn revision(&self) -> String {
        Notes(None).revision()
    }
    fn tools(&self) -> Vec<Tool> {
        Notes(None).tools()
    }
    fn inspect(&self, call: &ToolCall) -> Request {
        Notes(None).inspect(call)
    }
    async fn perform(
        &mut self,
        call: &ToolCall,
        version: &str,
        cancel: &Cancellation,
    ) -> Result<Outcome, Failure> {
        assert_eq!(version, "notes-v1");
        assert!(!cancel.is_cancelled());
        let key = call_key(self, call).unwrap();
        let project = self.roots.project_path().unwrap();
        let scratch = tempfile::NamedTempFile::new_in(project).unwrap();
        let mut note = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(project.join("note"))
            .unwrap();
        writeln!(note, "saved").unwrap();
        self.records.try_send(Record::Started(key.clone())).unwrap();
        self.release.notified().await;
        // A stop request still leaves us responsible for the open file and scratch space.
        drop(note);
        scratch.close().unwrap();
        if self.scenario == Scenario::Unknown {
            return Err(Failure::Unresolved);
        }
        self.records.try_send(Record::SavedAndCleaned(key)).unwrap();
        Ok(Outcome {
            failed: false,
            content: "saved".into(),
        })
    }
}

struct Job {
    _home: tempfile::TempDir,
    project: PathBuf,
    state: PathBuf,
    binding: Binding,
    turn: Turn,
    proposal: u64,
    decision: u64,
    key: String,
    terminal: Option<Record>,
    execution: Option<Execution>,
}

impl Job {
    fn authorize(&self) -> WorkspaceRoots {
        WorkspaceRoots::open(&self.project, &self.state, &[]).unwrap()
    }

    fn resume(&self, roots: &WorkspaceRoots) -> Session {
        let lease = roots.state_dir().unwrap();
        let dir = SessionDirectory::scan_checked(&self.state, |file| lease.confirm(file).is_ok())
            .unwrap();
        let item = dir.summary(&self.binding.session).unwrap();
        assert_eq!(item.binding(), &self.binding);
        let selected = dir.prepare_resume(&item).unwrap();
        roots.verify().unwrap();
        let mut log = selected.resume().unwrap();
        roots.verify().unwrap();
        assert!(matches!(log.take_execution(), Err(LogError::State)));
        log
    }

    fn check_effect(&self) {
        assert_eq!(fs::read_dir(&self.project).unwrap().count(), 1);
        assert_eq!(
            fs::read_to_string(self.project.join("note")).unwrap(),
            "saved\n"
        );
    }

    fn check_interruption(&self, log: &Session) {
        assert_eq!(log.state(), &State::Unresolved(self.key.clone()));
        assert!(matches!(
            log.since(self.decision).unwrap(),
            [Entry {
                action: Action::Interrupt,
                ..
            }]
        ));
        let held = self.execution.as_ref().unwrap();
        assert_eq!(held.call(), self.key);
        assert_eq!(held.decision(), self.decision);
    }

    fn check_replica(&self, log: &Session, proof: &Confirmation) {
        let replica = tempfile::Builder::new()
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir()
            .unwrap();
        for ext in ["json", "lock"] {
            let name = format!("{}.{ext}", self.binding.session);
            fs::copy(self.state.join(&name), replica.path().join(name)).unwrap();
        }
        let mut other = Session::open(replica.path(), self.binding.clone()).unwrap();
        assert_eq!(other.since(0), log.since(0));
        assert_eq!(other.reconcile("settle", proof), Err(LogError::Stale));
        assert_eq!(other.since(0), log.since(0));
    }
}

fn verify_approval(log: &[Entry], key: &str, proposal: u64) -> u64 {
    let [begin, assistant, offer, decision] = log else {
        panic!("expected one approved proposal")
    };
    assert!(matches!(&begin.action, Action::Begin { prompt } if prompt == "save"));
    assert!(
        matches!(&assistant.action, Action::Assistant { calls, .. } if calls.as_slice() == [key])
    );
    assert_eq!(offer.sequence, proposal);
    assert!(
        matches!(&offer.action, Action::Propose { call, version, .. }
        if call == key && version == "notes-v1")
    );
    assert!(
        matches!(&decision.action, Action::Decide { proposal: id, approve: true, version, .. }
        if *id == proposal && version == "notes-v1")
    );
    decision.sequence
}

async fn request(writer: &Client) -> u64 {
    assert_eq!(writer.send("original", "save"), Ok(true));
    wait(writer, true).await;
    let Phase::Pending(proposal) = writer.view(0).unwrap().phase else {
        panic!("missing proposal")
    };
    proposal
}

async fn run(scenario: Scenario) -> Job {
    let home = tempfile::tempdir().unwrap();
    let project = home.path().join("project");
    let state = home.path().join("state");
    fs::create_dir(&project).unwrap();
    let roots = WorkspaceRoots::initialize(&project, &state, &[]).unwrap();
    let (mut log, turn) = session_turn(&state);
    let binding = log.binding().clone();
    let mut inbox = log.execution_recovery().unwrap();
    let (tx, mut records) = mpsc::channel(2);
    let release = Arc::new(Notify::new());
    let executor = Executor {
        records: tx,
        release: release.clone(),
        roots: roots.clone(),
        scenario,
    };
    let guard = roots.clone();
    let app =
        App::open_guarded(log, executor, turn.clone(), move || guard.verify().is_ok()).unwrap();
    let writer = app.take_control().unwrap();
    let proposal = request(&writer).await;
    assert!(records.is_empty());
    assert_eq!(writer.approve(proposal, true), Ok(true));
    let Some(Record::Started(key)) = timeout(LIMIT, records.recv()).await.unwrap() else {
        panic!("no start")
    };
    assert!(matches!(inbox.take(), Err(LogError::Busy)));
    let snapshot = Session::inspect(&state, &binding).unwrap().unwrap();
    assert_eq!(snapshot.state(), &State::Executing(key.clone()));
    let prefix = snapshot.since(0).unwrap();
    let decision = verify_approval(prefix, &key, proposal);
    assert_eq!(writer.view(0).unwrap().cursor, decision);
    assert_eq!(writer.approve(proposal, true), Ok(false));
    assert_eq!(fs::read_dir(&project).unwrap().count(), 2);
    if let Scenario::Shutdown { revoke } = scenario {
        let next = app.take_control().unwrap();
        assert_eq!(writer.verify_control(), Err(Error::Denied));
        assert_eq!(next.send("new", "save"), Err(Error::Busy));
        if revoke {
            roots.revoke();
            assert_eq!(next.verify_control(), Err(Error::Denied));
        } else {
            assert_eq!(next.verify_control(), Ok(()));
        }
        let closing = start_shutdown(app, &next, true, true).await.unwrap();
        assert!(matches!(inbox.take(), Err(LogError::Busy)));
        assert!(matches!(
            Session::open(&state, binding.clone()),
            Err(LogError::Busy)
        ));
        assert!(records.is_empty());
        release.notify_one();
        timeout(LIMIT, closing).await.unwrap().unwrap().unwrap();
    } else {
        release.notify_one();
        if scenario == Scenario::Online {
            wait(&writer, false).await;
        } else {
            timeout(LIMIT, async {
                while writer.view(0).unwrap().phase != Phase::Unresolved {
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
        }
        assert!(matches!(inbox.take(), Err(LogError::Busy)));
        timeout(LIMIT, app.shutdown()).await.unwrap().unwrap();
    }
    assert_eq!(writer.verify_control(), Err(Error::Closed));
    assert!(records.is_closed());
    assert!(roots.try_release().is_ok());
    let terminal = records.try_recv().ok();
    assert!(records.is_empty());
    let execution = inbox.take().unwrap();
    assert!(inbox.take().unwrap().is_none());
    let job = Job {
        _home: home,
        project,
        state,
        binding,
        turn,
        proposal,
        decision,
        key,
        terminal,
        execution,
    };
    let authorized = job.authorize();
    let current = Session::inspect(&job.state, &job.binding).unwrap().unwrap();
    assert!(current.since(0).unwrap().starts_with(prefix));
    job.check_effect();
    assert!(authorized.try_release().is_ok());
    job
}

async fn replay(job: &Job, phase: Phase) {
    let roots = job.authorize();
    let log = job.resume(&roots);
    let gate = Arc::new(Gate::default());
    let guard = roots.clone();
    let app = App::open_guarded(
        log,
        Notes(Some(gate.clone())),
        job.turn.clone(),
        move || guard.verify().is_ok(),
    )
    .unwrap();
    let c = app.take_control().unwrap();
    let before = c.view(0).unwrap();
    assert_eq!(before.phase, phase);
    assert_eq!(c.approve(job.proposal, true), Ok(false));
    assert_eq!(c.approve(job.proposal, false), Err(Error::Conflict));
    assert_eq!(c.send("original", "save"), Ok(false));
    assert!(c.view(before.cursor).unwrap().lines.is_empty());
    if phase == Phase::Unresolved {
        assert_eq!(c.send("new", "save"), Err(Error::Busy));
        assert_eq!(c.resolve("checked"), Ok(()));
        assert_eq!(c.send("new", "save"), Err(Error::Busy));
        assert_eq!(c.view(0).unwrap().phase, Phase::Unresolved);
    } else {
        assert_eq!(c.send("new", "save"), Ok(true));
        wait(&c, true).await;
        let Phase::Pending(next) = c.view(0).unwrap().phase else {
            panic!("missing new proposal")
        };
        assert!(next > job.decision);
        assert_eq!(c.approve(next, false), Ok(true));
        wait(&c, false).await;
    }
    timeout(LIMIT, app.shutdown()).await.unwrap().unwrap();
    assert_eq!(gate.count.load(SeqCst), 0);
    job.check_effect();
    assert!(roots.try_release().is_ok());
}

#[tokio::test]
async fn revoked_during_cleanup_only_original_executor_can_settle_once() {
    let mut job = run(Scenario::Shutdown { revoke: true }).await;
    let roots = job.authorize();
    let mut log = job.resume(&roots);
    job.check_interruption(&log);
    assert_eq!(job.terminal, Some(Record::SavedAndCleaned(job.key.clone())));
    let proof = job
        .execution
        .take()
        .unwrap()
        .confirm(Disposition::Succeeded);
    job.check_replica(&log, &proof);
    let occupied = log.since(0).unwrap()[0].op.clone();
    assert_eq!(log.reconcile(&occupied, &proof), Err(LogError::Conflict));
    roots.verify().unwrap();
    let receipt = log.reconcile("settle", &proof).unwrap();
    assert!(receipt.fresh && !receipt.permits_execution());
    drop(log);
    let mut reopened = job.resume(&roots);
    let retry = reopened.reconcile("settle", &proof).unwrap();
    assert_eq!(retry.sequence, receipt.sequence);
    assert!(!retry.fresh && !retry.permits_execution());
    assert_eq!(
        reopened.reconcile("different", &proof),
        Err(LogError::State)
    );
    assert_eq!(reopened.state(), &State::Idle);
    assert!(matches!(reopened.since(job.decision).unwrap(), [
        Entry { action: Action::Interrupt, .. },
        Entry { action: Action::Settled { decision, call, outcome: Disposition::Succeeded }, .. }
    ] if *decision == job.decision && call == &job.key));
    drop(reopened);
    assert!(roots.try_release().is_ok());
    replay(&job, Phase::Idle).await;
    let roots = job.authorize();
    let mut later = job.resume(&roots);
    assert_eq!(later.reconcile("settle", &proof), Ok(retry));
    assert_eq!(
        later
            .since(0)
            .unwrap()
            .iter()
            .filter(|e| matches!(e.action, Action::Settled { .. }))
            .count(),
        1
    );
    drop(later);
    assert!(roots.try_release().is_ok());
}

#[tokio::test]
async fn takeover_and_shutdown_alone_still_record_the_real_result() {
    let job = run(Scenario::Shutdown { revoke: false }).await;
    assert_eq!(job.terminal, Some(Record::SavedAndCleaned(job.key.clone())));
    assert!(job.execution.is_none());
    let roots = job.authorize();
    let log = job.resume(&roots);
    assert_eq!(log.state(), &State::Idle);
    assert!(matches!(log.since(job.decision).unwrap(), [
        Entry { action: Action::Result { call, content, failed: false }, .. },
        Entry { action: Action::Finish { success: false, .. }, .. }
    ] if call == &job.key && content == "saved"));
    drop(log);
    assert!(roots.try_release().is_ok());
}

#[tokio::test]
async fn missing_executor_report_keeps_the_approved_effect_frozen() {
    let job = run(Scenario::Unknown).await;
    let roots = job.authorize();
    let mut log = job.resume(&roots);
    job.check_interruption(&log);
    assert!(job.terminal.is_none());
    assert!(matches!(log.execution_recovery(), Err(LogError::State)));
    drop(log);
    assert!(roots.try_release().is_ok());
    replay(&job, Phase::Unresolved).await;
    let roots = job.authorize();
    let log = job.resume(&roots);
    assert_eq!(log.state(), &State::Unresolved(job.key.clone()));
    assert!(matches!(log.since(job.decision).unwrap(), [
        Entry { action: Action::Interrupt, .. },
        Entry { action: Action::Note { note }, .. }
    ] if note == "checked"));
    drop(log);
    assert!(roots.try_release().is_ok());
}

#[tokio::test]
async fn online_result_consumes_the_reporting_handle() {
    let job = run(Scenario::Online).await;
    assert_eq!(job.terminal, Some(Record::SavedAndCleaned(job.key.clone())));
    assert!(job.execution.is_none());
    let roots = job.authorize();
    let log = job.resume(&roots);
    assert_eq!(log.state(), &State::Idle);
    assert!(matches!(log.since(job.decision).unwrap(), [
        Entry { action: Action::Result { call, content, failed: false }, .. },
        Entry { action: Action::Assistant { .. }, .. },
        Entry { action: Action::Finish { success: true, .. }, .. }
    ] if call == &job.key && content == "saved"));
    drop(log);
    assert!(roots.try_release().is_ok());
    replay(&job, Phase::Idle).await;
}

#[tokio::test]
async fn revoked_at_first_check_after_approval_exactly_proves_no_delivery() {
    let dir = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let (mut log, turn) = session_turn(dir.path());
    let binding = log.binding().clone();
    let mut inbox = log.execution_recovery().unwrap();
    let gate = Arc::new(Gate::default());
    let denied = Arc::new(Notify::new());
    let app = App::open_guarded(log, Notes(Some(gate.clone())), turn, {
        let root = dir.path().to_owned();
        let original = binding.clone();
        let denied = denied.clone();
        let revoked = std::cell::Cell::new(false);
        move || {
            if revoked.get() {
                return false;
            }
            // Test-only local grant. Inspect only this private four-entry fixture.
            let snapshot = Session::inspect(&root, &original).unwrap().unwrap();
            assert!(snapshot.revision() <= 4);
            if matches!(snapshot.state(), State::Executing(_)) {
                revoked.set(true);
                denied.notify_one();
                return false;
            }
            true
        }
    })
    .unwrap();
    let writer = app.take_control().unwrap();
    let id = request(&writer).await;
    assert_eq!(writer.approve(id, true), Ok(true));
    timeout(LIMIT, denied.notified()).await.unwrap();
    assert_eq!(writer.verify_control(), Err(Error::Denied));
    timeout(LIMIT, app.shutdown()).await.unwrap().unwrap();
    // The only dispatch port has been destroyed. Its synchronous entry count
    // covers every possible launch, independent of the session transcript.
    assert_eq!(Arc::strong_count(&gate), 1);
    assert_eq!(gate.count.load(SeqCst), 0);
    let held = inbox.take().unwrap().unwrap();
    assert!(inbox.take().unwrap().is_none());
    let mut log = Session::open(dir.path(), binding).unwrap();
    assert_eq!(log.state(), &State::Unresolved(held.call().into()));
    let [
        prefix @ ..,
        Entry {
            action: Action::Interrupt,
            ..
        },
    ] = log.since(0).unwrap()
    else {
        panic!("missing interrupt")
    };
    let decision = verify_approval(prefix, held.call(), id);
    assert_eq!(held.decision(), decision);
    let proof = held.confirm(Disposition::NotStarted);
    let receipt = log.reconcile("no-start", &proof).unwrap();
    assert!(receipt.fresh && !receipt.permits_execution());
    assert!(matches!(log.since(decision + 1).unwrap(), [
        Entry { action: Action::Settled { decision: seq, outcome: Disposition::NotStarted, .. }, .. }
    ] if *seq == decision));
    assert_eq!(log.state(), &State::Idle);
}
