//! 本地计数与真实 Session。只通过公开调用验证准入和恢复。
use loushang::{
    agent::{Exit, Failure},
    ai::{self, Cancellation, Tool, ToolCall},
    harness::{Action, Binding, Entry, Error, Session, State, governance::*},
};
use serde_json::{Value, json};
use std::{
    os::unix::fs::PermissionsExt,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::SeqCst},
    },
    time::Duration,
};

fn directory() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}

fn binding(session: &str) -> Binding {
    Binding {
        product: "notes".into(),
        workspace: "local".into(),
        session: session.into(),
        model: model().id().to_string(),
    }
}

fn model() -> ai::Model {
    ai::Catalog::from_json(include_str!("../data/lab.json"))
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}
#[derive(Default)]
struct Notes {
    entered: Vec<String>,
    checks: AtomicUsize,
    during: Option<std::path::PathBuf>,
    observe: bool,
}

#[async_trait::async_trait]
impl Product for Notes {
    fn instructions(&self) -> String {
        "save".into()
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
    fn inspect(&self, c: &ToolCall) -> Request {
        self.checks.fetch_add(1, SeqCst);
        if self.observe {
            return Request::Observed(Outcome {
                content: "read".into(),
                failed: false,
            });
        }
        Request::Approval {
            summary: "save test note".into(),
            version: call_key(self, c).unwrap(),
        }
    }
    async fn perform(
        &mut self,
        c: &ToolCall,
        v: &str,
        t: &Cancellation,
    ) -> Result<Outcome, Failure> {
        assert_eq!(v, call_key(self, c).unwrap());
        assert!(!t.is_cancelled());
        self.entered.push(c.id.clone());
        if let Some(path) = self.during.take() {
            disconnect(&path);
        }
        Ok(Outcome {
            content: "saved".into(),
            failed: false,
        })
    }
}

use std::{fs, path::Path};

struct Breakpoint<'a> {
    fault: Fault,
    path: &'a Path,
    denied: bool,
    approvals: usize,
}

#[async_trait::async_trait]
impl Interaction for Breakpoint<'_> {
    fn text(&mut self, _: &str) {}

    fn committed(&mut self, e: &Entry) {
        if self.fault == Fault::Commit(e.sequence) {
            disconnect(self.path);
        } else if self.fault == Fault::ReadOnly(e.sequence) {
            chmod(self.path.parent().unwrap(), 0o500);
        }
    }

    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        self.approvals += 1;
        if self.fault == Fault::Answer {
            disconnect(self.path);
        } else if self.fault == Fault::ReadOnlyAnswer {
            chmod(self.path.parent().unwrap(), 0o500);
        }
        Some(!self.denied)
    }
}

impl Breakpoint<'_> {
    fn restore(&self, entries: &[Entry]) {
        if let Fault::ReadOnly(_) | Fault::ReadOnlyAnswer | Fault::ReadOnlyBinding = self.fault {
            let dir = self.path.parent().unwrap();
            let snapshot = Session::inspect(dir, &binding("writer")).unwrap().unwrap();
            assert_eq!(snapshot.since(0).unwrap(), entries);
            chmod(dir, 0o700);
        } else {
            fs::rename(self.path.with_extension("hold"), self.path).unwrap();
        }
    }
}

fn disconnect(path: &Path) {
    fs::rename(path, path.with_extension("hold")).unwrap();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    None,
    Commit(u64),
    ReadOnly(u64),
    ReadOnlyAnswer,
    ReadOnlyBinding,
    Answer,
    Entered,
    Binding,
}

#[derive(Default)]
struct Probe {
    records: AtomicUsize,
    prepare: AtomicUsize,
    send: AtomicUsize,
}

struct Local(Arc<Probe>);
#[async_trait::async_trait]
impl ai::Adapter for Local {
    fn prepare(&self, r: ai::Request<'_>) -> Result<Value, ai::CallError> {
        self.0.prepare.fetch_add(1, SeqCst);
        Ok(json!(matches!(
            r.context.messages.last(),
            Some(ai::Message::Tool { .. })
        )))
    }

    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), ai::CallError> {
        use ai::{Part, Stop};
        self.0.send.fetch_add(1, SeqCst);
        if body == true {
            out.emit(Part::Text("done".into())).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        for index in 0..2 {
            out.emit(Part::ToolStart {
                index,
                id: format!("op{index}"),
                name: "save".into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index,
                fragment: json!({"value": index}).to_string(),
            })
            .await?;
        }
        out.emit(Part::End(Stop::ToolUse)).await
    }
}

#[async_trait::async_trait]
impl ai::Recorder for Probe {
    async fn record(&self, _: ai::Prepared<'_>) -> Result<(), ai::CallError> {
        self.records.fetch_add(1, SeqCst);
        Ok(())
    }
}

type BindFault<'a> = (&'a Path, fn(&Path));

struct Ledger<'a> {
    calls: Vec<(u16, u64)>,
    break_at: Option<BindFault<'a>>,
    counts: Arc<Probe>,
}

impl Recording for Ledger<'_> {
    fn bind(&mut self, site: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure> {
        self.calls.push((site.round, site.head));
        // Deliberate fault injection during a normally pure binding.
        if let Some((path, inject)) = self.break_at.take() {
            inject(path);
        }
        Ok(self.counts.clone())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Plain,
    Fixed,
    Bound,
}

async fn start(
    s: &mut Session,
    p: &mut Notes,
    ui: &mut Breakpoint<'_>,
    mode: Mode,
    ledger: &mut Ledger<'_>,
) -> Result<Start, Failure> {
    let mut turn = Turn::new(model());
    turn.options = ai::CallOptions::with_adapter(Local(ledger.counts.clone()));
    let mut r = Run {
        session: s,
        product: p,
        ui,
        approval_timeout: Duration::from_secs(30),
    };
    if mode == Mode::Bound {
        r.start_recorded("save", "draft", turn, ledger).await
    } else {
        if mode == Mode::Fixed {
            turn.options.recorder = Some(ledger.counts.clone());
        }
        r.start("save", "draft", turn).await
    }
}

struct Case {
    fault: Fault,
    head: usize,
    checks: usize,
    approvals: usize,
    entered: usize,
    sent: usize,
}

impl Case {
    fn new(
        fault: Fault,
        head: usize,
        checks: usize,
        approvals: usize,
        entered: usize,
        sent: usize,
    ) -> Self {
        Self {
            fault,
            head,
            checks,
            approvals,
            entered,
            sent,
        }
    }

    async fn check(&self, mode: Mode) {
        let dir = directory();
        let path = dir.path().join("writer.json");
        let mut s = Session::open(dir.path(), binding("writer")).unwrap();
        let mut p = Notes {
            during: (self.fault == Fault::Entered).then(|| path.clone()),
            ..Notes::default()
        };
        let mut ui = Breakpoint {
            fault: self.fault,
            path: &path,
            approvals: 0,
            denied: false,
        };
        let mut ledger = Ledger {
            calls: vec![],
            break_at: match self.fault {
                Fault::Binding => Some((&path, disconnect)),
                Fault::ReadOnlyBinding => Some((dir.path(), |root| chmod(root, 0o500))),
                _ => None,
            },
            counts: Arc::default(),
        };
        let result = start(&mut s, &mut p, &mut ui, mode, &mut ledger).await;
        let status = match &result {
            Ok(Start::Finished(report)) => format!("{:?}", report.exit),
            Ok(Start::Replayed(_)) => panic!(),
            Err(e) => format!("Err({e:?})"),
        };
        println!(
            "{mode:?} {:?} bind={:?} prepare={} record={} send={} inspect={} approve={} perform={:?} result={status}",
            self.fault,
            ledger.calls,
            ledger.counts.prepare.load(SeqCst),
            ledger.counts.records.load(SeqCst),
            ledger.counts.send.load(SeqCst),
            p.checks.load(SeqCst),
            ui.approvals,
            p.entered
        );
        self.counts(&p, &ui, mode, &ledger);
        let entries = s.since(0).unwrap().to_vec();
        assert_eq!(entries.len(), self.head);
        let unresolved = matches!(self.head, 4 | 7);
        self.assert_outcome(result, &s, &entries, unresolved);
        if self.fault != Fault::None {
            ui.restore(&entries);
            assert_eq!(s.recover(), Err(Error::Io));
            assert!(matches!(s.take_execution(), Err(Error::Io)));
            assert!(matches!(
                start(&mut s, &mut p, &mut ui, mode, &mut ledger).await,
                Err(Failure::Storage)
            ));
        }
        drop(s);
        let mut s = Session::open(dir.path(), binding("writer")).unwrap();
        check_history(&s, &entries, unresolved);
        let old = s.since(0).unwrap().to_vec();
        assert!(matches!(
            start(&mut s, &mut p, &mut ui, mode, &mut ledger).await,
            Ok(Start::Replayed(1))
        ));
        assert_no_new_execution(&mut s, &entries, unresolved);
        assert_eq!(s.since(0).unwrap(), old);
        self.counts(&p, &ui, mode, &ledger);
    }

    fn assert_outcome(
        &self,
        result: Result<Start, Failure>,
        session: &Session,
        entries: &[Entry],
        unresolved: bool,
    ) {
        if self.fault == Fault::None {
            assert!(matches!(result, Ok(Start::Finished(r)) if r.exit == Exit::Complete));
        } else if unresolved {
            assert!(
                matches!(result, Ok(Start::Finished(r)) if r.exit == Exit::Failed(Failure::Unresolved))
            );
            assert!(matches!(
                entries.last().map(|e| &e.action),
                Some(Action::Decide { approve: true, .. })
            ));
            assert!(matches!(session.state(), State::Executing(_)));
        } else {
            assert!(matches!(result, Err(Failure::Storage)));
        }
    }

    fn counts(&self, p: &Notes, ui: &Breakpoint<'_>, mode: Mode, ledger: &Ledger<'_>) {
        assert_eq!(ui.approvals, self.approvals);
        assert_eq!(p.checks.load(SeqCst), self.checks);
        assert_eq!(p.entered, ["op0", "op1"][..self.entered]);
        assert_eq!(ledger.counts.prepare.load(SeqCst), self.sent);
        assert_eq!(ledger.counts.send.load(SeqCst), self.sent);
        assert_eq!(
            ledger.counts.records.load(SeqCst),
            if mode == Mode::Plain { 0 } else { self.sent }
        );
        let bindings = if mode == Mode::Bound {
            self.sent
                + usize::from(matches!(
                    self.fault,
                    Fault::Binding | Fault::ReadOnlyBinding
                ))
        } else {
            0
        };
        assert_eq!(ledger.calls, [(1, 1), (2, 8)][..bindings]);
    }
}

fn assert_no_new_execution(s: &mut Session, entries: &[Entry], unresolved: bool) {
    for e in entries {
        let receipt = s.apply(&e.op, e.action.clone()).unwrap();
        assert!(!receipt.fresh && !receipt.permits_execution());
        assert_eq!(receipt.sequence, e.sequence);
    }
    assert!(matches!(s.take_execution(), Err(Error::State)));
    if unresolved {
        assert_eq!(
            s.apply(
                "new",
                Action::Begin {
                    prompt: "new".into()
                }
            ),
            Err(Error::State)
        );
    }
}

fn check_history(s: &Session, entries: &[Entry], unresolved: bool) {
    assert_eq!(&s.since(0).unwrap()[..entries.len()], entries);
    let tail = s.since(entries.len() as u64).unwrap();
    if entries.len() == 10 {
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
    if entries.len() == 1 {
        assert_eq!(s.state(), &State::Idle);
        return;
    }
    let Action::Assistant { calls, .. } = &entries[1].action else {
        panic!()
    };
    assert_eq!(calls.len(), 2);
    for (i, at) in [5, 8].into_iter().enumerate() {
        if entries.len() >= at {
            assert!(
                matches!(&entries[at-1].action, Action::Result{call,failed:false,content} if call==&calls[i] && content=="saved")
            );
        }
    }
    if unresolved {
        assert_eq!(
            s.state(),
            &State::Unresolved(calls[usize::from(entries.len() == 7)].clone())
        );
    } else {
        assert_eq!(s.state(), &State::Idle);
    }
}

#[tokio::test]
async fn proposal() {
    Case::new(Fault::Commit(3), 3, 1, 0, 0, 1)
        .check(Mode::Plain)
        .await;
}
#[tokio::test]
async fn second_proposal() {
    Case::new(Fault::Commit(6), 6, 3, 1, 1, 1)
        .check(Mode::Plain)
        .await;
}
#[tokio::test]
async fn answered() {
    Case::new(Fault::Answer, 3, 1, 1, 0, 1)
        .check(Mode::Plain)
        .await;
}
#[tokio::test]
async fn bind() {
    Case::new(Fault::Binding, 1, 0, 0, 0, 0)
        .check(Mode::Bound)
        .await;
}
#[tokio::test]
async fn after_batch() {
    Case::new(Fault::Commit(2), 2, 0, 0, 0, 1)
        .check(Mode::Plain)
        .await;
}
#[tokio::test]
async fn after_first_result() {
    Case::new(Fault::Commit(5), 5, 2, 1, 1, 1)
        .check(Mode::Plain)
        .await;
}
#[tokio::test]
async fn matrix() {
    use Fault::Commit;
    for mode in [Mode::Plain, Mode::Fixed, Mode::Bound] {
        for case in [
            Case::new(Fault::None, 10, 4, 2, 2, 2),
            Case::new(Commit(1), 1, 0, 0, 0, 0),
            Case::new(Commit(4), 4, 2, 1, 0, 1),
            Case::new(Commit(7), 7, 4, 2, 1, 1),
            Case::new(Commit(8), 8, 4, 2, 2, 1),
            Case::new(Commit(9), 9, 4, 2, 2, 2),
            Case::new(Fault::Entered, 4, 2, 1, 1, 1),
        ] {
            case.check(mode).await;
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Drift {
    SameBytes,
    SameInode,
    Marker,
}

struct Swap<'a> {
    fault: Drift,
    path: &'a Path,
    original: Vec<u8>,
    notices: Vec<String>,
}

#[async_trait::async_trait]
impl Interaction for Swap<'_> {
    fn text(&mut self, _: &str) {}
    fn notice(&mut self, s: &str) {
        self.notices.push(s.into());
    }
    fn committed(&mut self, e: &Entry) {
        if e.sequence == 4 {
            assert!(matches!(e.action, Action::Decide { approve: true, .. }));
            match self.fault {
                Drift::SameBytes => {
                    disconnect(self.path);
                    fs::copy(self.path.with_extension("hold"), self.path).unwrap();
                }
                Drift::SameInode => {
                    self.original = fs::read(self.path).unwrap();
                    let mut changed = self.original.clone();
                    changed[0] ^= 1;
                    fs::write(self.path, changed).unwrap();
                }
                Drift::Marker => {
                    fs::rename(
                        self.path.with_extension("lock"),
                        self.path.with_extension("hold"),
                    )
                    .unwrap();
                }
            }
        }
    }

    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        Some(true)
    }
}

#[tokio::test]
async fn handoff_rejects_renamed_marker_replacement_or_modified_contents() {
    for fault in [Drift::SameBytes, Drift::SameInode, Drift::Marker] {
        let dir = directory();
        let path = dir.path().join("writer.json");
        let mut ui = Swap {
            fault,
            path: &path,
            original: vec![],
            notices: vec![],
        };
        let mut s = Session::open(dir.path(), binding("writer")).unwrap();
        let mut p = Notes::default();
        let mut turn = Turn::new(model());
        let events = Arc::<Probe>::default();
        turn.options = ai::CallOptions::with_adapter(Local(events.clone()));
        let result = Run {
            session: &mut s,
            ui: &mut ui,
            product: &mut p,
            approval_timeout: Duration::from_secs(30),
        }
        .start("save", "draft", turn)
        .await;
        assert!(
            matches!(result,Ok(Start::Finished(r)) if r.exit==Exit::Failed(Failure::Unresolved))
        );
        assert!(p.entered.is_empty());
        assert_eq!(events.send.load(SeqCst), 1);
        assert!(ui.notices.is_empty(), "lost writer: {:?}", ui.notices);
        match fault {
            Drift::SameBytes => fs::rename(path.with_extension("hold"), &path).unwrap(),
            Drift::SameInode => fs::write(&path, &ui.original).unwrap(),
            Drift::Marker => {
                fs::rename(path.with_extension("hold"), path.with_extension("lock")).unwrap()
            }
        }
        assert_eq!(s.recover(), Err(Error::Io));
        drop(s);
        let reopened = Session::open(dir.path(), binding("writer")).unwrap();
        assert!(matches!(reopened.state(), State::Unresolved(_)));
        println!("{fault:?} send=1 perform=0 unresolved");
    }
}

#[path = "authority_start/edges.rs"]
mod edges;

fn chmod(dir: &Path, mode: u32) {
    fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap();
    assert_eq!(
        fs::metadata(dir).unwrap().permissions().mode() & 0o777,
        mode
    );
}

#[tokio::test]
async fn readonly_begin() {
    for mode in [Mode::Plain, Mode::Fixed, Mode::Bound] {
        Case::new(Fault::ReadOnly(1), 1, 0, 0, 0, 0)
            .check(mode)
            .await;
    }
}

#[tokio::test]
async fn readonly_during_binding_or_approval() {
    Case::new(Fault::ReadOnlyBinding, 1, 0, 0, 0, 0)
        .check(Mode::Bound)
        .await;
    Case::new(Fault::ReadOnlyAnswer, 3, 1, 1, 0, 1)
        .check(Mode::Bound)
        .await;
}

#[tokio::test]
async fn readonly_handoff() {
    for mode in [Mode::Plain, Mode::Fixed, Mode::Bound] {
        Case::new(Fault::ReadOnly(4), 4, 2, 1, 0, 1)
            .check(mode)
            .await;
    }
}

#[tokio::test]
async fn readonly_boundaries() {
    use Fault::ReadOnly;
    for case in [
        Case::new(ReadOnly(2), 2, 0, 0, 0, 1),
        Case::new(ReadOnly(3), 3, 1, 0, 0, 1),
        Case::new(ReadOnly(5), 5, 2, 1, 1, 1),
        Case::new(ReadOnly(6), 6, 3, 1, 1, 1),
        Case::new(ReadOnly(7), 7, 4, 2, 1, 1),
        Case::new(ReadOnly(8), 8, 4, 2, 2, 1),
        Case::new(ReadOnly(9), 9, 4, 2, 2, 2),
    ] {
        case.check(Mode::Plain).await;
    }
}

#[test]
fn writer_access_differs_from_read_only_history() {
    use loushang::harness::SessionDirectory;
    let dir = directory();
    let b = binding("writer");
    let mut s = Session::open(dir.path(), b.clone()).unwrap();
    let log = dir.path().join("writer.json");
    chmod(&log, 0o400);
    s.apply(
        "go",
        Action::Begin {
            prompt: "one".into(),
        },
    )
    .unwrap();
    s.apply(
        "done",
        Action::Finish {
            success: true,
            reason: "ok".into(),
        },
    )
    .unwrap();
    let history = s.since(0).unwrap().to_vec();
    chmod(dir.path(), 0o500);
    assert_eq!(s.recover(), Err(Error::Io));
    drop(s);
    let list = SessionDirectory::scan(dir.path()).unwrap();
    let selected = list
        .prepare_resume(&list.summary("writer").unwrap())
        .unwrap();
    assert_eq!(selected.snapshot().since(0).unwrap(), history);
    assert!(Session::open(dir.path(), b.clone()).is_err());
    assert_eq!(
        Session::inspect(dir.path(), &b)
            .unwrap()
            .unwrap()
            .since(0)
            .unwrap(),
        history
    );
    chmod(dir.path(), 0o700);
    let s = selected.resume().unwrap();
    assert_eq!(s.since(0).unwrap(), history);
    assert_eq!(s.state(), &State::Idle);
}

#[test]
fn missing_directory_read_or_search_or_lost_privacy_invalidates_writer() {
    for mode in [0o300, 0o600, 0o750] {
        let dir = directory();
        let mut s = Session::open(dir.path(), binding("writer")).unwrap();
        chmod(dir.path(), mode);
        assert_eq!(s.recover(), Err(Error::Io));
        chmod(dir.path(), 0o700);
        assert_eq!(s.recover(), Err(Error::Io));
        drop(s);
        assert_eq!(
            Session::open(dir.path(), binding("writer"))
                .unwrap()
                .state(),
            &State::Idle
        );
    }
}
