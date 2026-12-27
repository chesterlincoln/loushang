use super::*;
use crate::{
    ai::Cancellation,
    harness::{Action, Binding, Entry, SessionSnapshot, governance::control, storage},
};
use std::{
    cell::Cell,
    fs,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::Path,
    process,
};

thread_local! {
    static STOP:Cell<(Option<&'static str>,usize)>=const{Cell::new((None,0))};
}

pub(super) fn fault(point: Option<&str>) -> bool {
    let (armed, skip) = STOP.get();
    if point != armed || armed.is_none() {
        return false;
    }
    if skip > 0 {
        STOP.set((armed, skip - 1));
        return false;
    }
    true
}

fn layout(root: &Path) -> Site {
    Site {
        registry: root.join("book"),
        depot: root.join("depot"),
        project: root.join("project"),
        owner: root.join("owner"),
        sessions: root.join("sessions"),
    }
}

fn job(base: Head) -> Job {
    Job {
        base,
        plan: "plan".into(),
        executor: "executor".into(),
        id: "job".into(),
        call: format!("{}.{}", "a".repeat(64), "b".repeat(64)),
    }
}

fn fixture(root: &Path) -> (Site, Job, Session) {
    let site = layout(root);
    for path in [&site.registry, &site.depot, &site.project, &site.sessions] {
        fs::DirBuilder::new().mode(0o700).create(path).unwrap();
    }
    File::options()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&site.owner)
        .unwrap();
    let binding = Binding {
        session: "s".into(),
        model: "m".into(),
        workspace: "w".into(),
        product: "p".into(),
    };
    let mut writer = Session::open(&site.sessions, binding.clone()).unwrap();
    writer
        .apply(
            "begin",
            Action::Begin {
                prompt: "work".into(),
            },
        )
        .unwrap();
    let base = Head {
        source: "source".into(),
        writer: 2,
        binding,
        history: writer.custody_head().unwrap(),
        inputs: None,
    };
    let mut order = job(base);
    writer
        .apply(
            "request",
            Action::Assistant {
                text: String::new(),
                calls: vec![order.call.clone()],
            },
        )
        .unwrap();
    order.base.history = writer.custody_head().unwrap();
    writer
        .apply(
            "proposal",
            Action::Propose {
                call: order.call.clone(),
                summary: "check".into(),
                version: "one".into(),
                expires: 10,
            },
        )
        .unwrap();
    writer
        .apply(
            "decision",
            Action::Decide {
                proposal: 3,
                approve: true,
                version: "one".into(),
                now: 5,
            },
        )
        .unwrap();
    (site, order, writer)
}

fn proposal(job: Job) -> Proposal {
    Proposal {
        job,
        summary: "check".into(),
        version: "one".into(),
        impact: Impact {
            action: "write".into(),
            target: "target".into(),
            permissions: "local".into(),
            parameters: "p".into(),
            consequences: "saved".into(),
        },
    }
}

fn gate() -> (control::Controller, ExecutionGate) {
    let (mut issuer, mut gate) = control::bind(|| true);
    let ticket = issuer.grant(1, Scope::Execute).unwrap();
    gate.begin(1, &ticket, 1, &Cancellation::new()).unwrap();
    (issuer, gate)
}

fn approved(root: &Path, cut: Option<&'static str>) -> (Custody, Session) {
    let (site, job, mut writer) = fixture(root);
    let choice = proposal(job);
    let (_issuer, gate) = gate();
    let cancel = Cancellation::new();
    let (book, admission) = Custody::reserve(site, &choice, &gate, |_| true).unwrap();
    admission.retain(&mut writer).unwrap();
    STOP.set((cut, 0));
    let result = admission.dispatch(&mut writer, &cancel);
    assert_eq!(result.is_err(), cut.is_some());
    assert!(gate.pending().unwrap());
    (book, writer)
}

fn owner(root: &Path) -> File {
    File::open(root.join("owner")).unwrap()
}

#[test]
fn lost_dispatch_receipt_freezes_after_process_exit() {
    if let Some(root) = std::env::var_os("CUSTODY_DISPATCH_CUT") {
        let root = Path::new(&root);
        let (book, _writer) = approved(root, Some("after-dispatch"));
        let base = &book.0.job.base;
        let bytes = serde_json::to_vec(&(&base.binding, &base.history)).unwrap();
        fs::write(root.join("job"), bytes).unwrap();
        assert!(book.0.lock().unwrap().load().unwrap().claim.phase == Phase::Crossing);
        process::exit(73);
    }
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    let status = process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", std::thread::current().name().unwrap()])
        .env_clear()
        .env("CUSTODY_DISPATCH_CUT", root)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(73));
    let (binding, history) = serde_json::from_slice(&fs::read(root.join("job")).unwrap()).unwrap();
    let job = job(Head {
        binding,
        history,
        inputs: None,
        source: "source".into(),
        writer: 2,
    });
    assert!(matches!(
        Custody::connect(layout(root), job.clone(), Box::new(|_| true), true),
        Err(Error::Conflict)
    ));
    let book = Custody::open(layout(root), job, |_| true).unwrap();
    let worker = book.recorder(owner(root)).unwrap();
    assert_eq!(worker.not_delivered(), Err(Error::Stale));
    assert_eq!(worker.rejected(), Err(Error::Stale));
    assert_eq!(book.observer().lookup("job"), Err(Error::Stale));
    assert_eq!(
        book.executor(owner(root)).unwrap().settle("job"),
        Err(Error::Stale)
    );
}

#[test]
fn visible_receipt_requires_successful_directory_sync() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (book, writer) = approved(root, None);
    drop(writer);
    let worker = book.recorder(owner(root)).unwrap();
    worker.rejected().unwrap();
    worker.cleaned().unwrap();
    let signer = book.executor(owner(root)).unwrap();
    // Allow the initial read and the interruption receipt, fail final publication.
    STOP.set((Some("book"), 2));
    assert_eq!(signer.settle("job"), Err(Error::Io));
    let history = book.0.site.sessions.join("s.json");
    let committed = fs::read(&history).unwrap();
    let read = Session::inspect(&book.0.site.sessions, &book.0.job.base.binding)
        .unwrap()
        .unwrap();
    assert_eq!(read.find("job").unwrap().sequence, 6);
    assert_eq!(book.observer().lookup("job"), Err(Error::Io));
    assert_eq!(signer.settle("job"), Err(Error::Io));
    STOP.set((None, 0));
    assert_eq!(signer.settle("job"), Ok(6));
    // Even with a matching history head, dropping the receipt from this
    // in-memory copy must prevent the verifier from projecting success.
    let mut record = book.0.lock().unwrap().load().unwrap();
    assert_eq!(record.duty.receipt.take(), Some(6));
    assert_eq!(book.0.report(&record, &read), Err(Error::Conflict));
    assert_eq!(fs::read(history).unwrap(), committed);
}

fn legacy(writer: &Session) -> Vec<Entry> {
    let mut log = writer.since(0).unwrap().to_vec();
    log.push(Entry {
        sequence: 5,
        op: "stop".into(),
        action: Action::Interrupt,
    });
    log.push(Entry {
        sequence: 6,
        op: "old".into(),
        action: Action::Resolve {
            note: "unverified".into(),
        },
    });
    log
}

#[test]
fn old_resolution_cannot_complete_an_execution() {
    let dir = tempfile::tempdir().unwrap();
    let (book, writer) = approved(dir.path(), None);
    let entries = legacy(&writer);
    let binding = writer.binding();
    let bytes = serde_json::to_vec(&serde_json::json!({
        "format":1,"binding":binding,"entries":entries,
        "digest":storage::checksum(binding,&entries).unwrap(),
    }))
    .unwrap();
    let path = book.0.site.sessions.join("s.json");
    fs::write(&path, &bytes).unwrap();
    let view: SessionSnapshot = Session::inspect(&book.0.site.sessions, binding)
        .unwrap()
        .unwrap();
    let order = book.0.job.order(&writer.custody_head().unwrap());
    assert_eq!(
        execution_audit::inspect(&view, &order, None),
        Err(Error::Stale)
    );
    drop(writer);
    assert_eq!(book.observer().lookup("job"), Err(Error::Version));
    assert_eq!(
        book.executor(owner(dir.path())).unwrap().settle("job"),
        Err(Error::Version)
    );
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn journal_reopens_under_restrictive_umask() {
    if let Some(root) = std::env::var_os("CUSTODY_MASK_ROOT") {
        let path = Path::new(&root);
        let journal = files::Journal::acquire(path, "book").unwrap();
        journal.save(&1, true).unwrap();
        journal.save(&2, false).unwrap();
        return;
    }
    use std::os::unix::fs::MetadataExt;
    let dir = tempfile::tempdir().unwrap();
    let status = process::Command::new("/bin/sh")
        .args(["-c", r#"umask 0477 && exec "$1" --exact "$2""#, "test"])
        .arg(std::env::current_exe().unwrap())
        .arg(std::thread::current().name().unwrap())
        .env_clear()
        .env("CUSTODY_MASK_ROOT", dir.path())
        .status()
        .unwrap();
    assert!(status.success());
    let mode = dir.path().join("book").metadata().unwrap().mode();
    assert_eq!(mode & 0o7777, 0o600);
    let journal = files::Journal::acquire(dir.path(), "book").unwrap();
    assert_eq!(journal.read::<i32>().unwrap().0, 2);
}

#[test]
fn failed_claim_directory_sync_leaves_an_orphan() {
    let home = tempfile::tempdir().unwrap();
    let (site, job, mut writer) = fixture(home.path());
    let choice = proposal(job);
    let (_issuer, gate) = gate();
    let (book, admission) = Custody::reserve(site.clone(), &choice, &gate, |_| true).unwrap();
    STOP.set((Some("claim"), 0));
    assert_eq!(
        admission.retain(&mut writer),
        Err(crate::agent::Failure::Unresolved)
    );
    STOP.set((None, 0));
    assert!(site.depot.join("claim").is_file());
    assert!(gate.pending().unwrap());
    assert_eq!(book.observer().lookup("job"), Err(Error::Conflict));
    drop(admission);
    drop(book);
    assert!(matches!(
        Custody::open(site, choice.job, |_| true),
        Err(Error::Conflict)
    ));
}

#[test]
fn synchronous_gate_refusal_preserves_the_undelivered_claim() {
    let home = tempfile::tempdir().unwrap();
    let (site, job, mut writer) = fixture(home.path());
    let choice = proposal(job);
    let (_issuer, gate) = gate();
    let cancel = Cancellation::new();
    let (book, admission) = Custody::reserve(site, &choice, &gate, |_| true).unwrap();
    admission.retain(&mut writer).unwrap();
    cancel.cancel();
    assert_eq!(
        admission.dispatch(&mut writer, &cancel),
        Err(crate::agent::Failure::Unresolved)
    );
    assert!(gate.pending().unwrap());
    drop(writer);
    let worker = book.recorder(owner(home.path())).unwrap();
    assert_eq!(worker.facts().unwrap(), [Fact::Reserved]);
    worker.not_delivered().unwrap();
}
