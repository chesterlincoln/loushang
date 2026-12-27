#[path = "../scripts/tool-consumer/custody/host.rs"]
mod host;
use host::*;
use loushang::agent::Failure;
use loushang::harness::{
    Action,
    Disposition::{Cancelled, Failed, NotStarted, Succeeded},
    Error,
    custody::{Custody, Right},
    execution_audit::Fact::*,
    governance::{approval::Impact, call_key},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[tokio::test]
async fn only_the_original_executor_records_facts_in_order() {
    let home = tempfile::tempdir().unwrap();
    let mut h = Host::new(home.path()).unwrap();
    let revoked = Arc::new(AtomicBool::new(false));
    let flag = revoked.clone();
    let (book, admission) = Custody::reserve(h.site.clone(), &h.proposal, &h.gate, move |right| {
        right != Right::Record || !flag.load(Ordering::Acquire)
    })
    .unwrap();
    let other = tempfile::tempfile().unwrap();
    assert!(matches!(book.recorder(other), Err(Error::Denied)));
    let w = book.recorder(h.owner().unwrap()).unwrap();
    assert_eq!(w.started(), Err(Error::State));
    let mut product = ProductPort::default();
    assert_eq!(
        run(admission, &mut h.writer, &mut h.ui, &h.call, &mut product)
            .await
            .unwrap_err(),
        Failure::Unresolved
    );
    assert_eq!(w.facts().unwrap(), [Reserved, Dispatched]);
    assert_eq!(w.not_delivered(), Err(Error::Busy));
    assert_eq!(w.cleaned(), Err(Error::State));
    w.started().unwrap();
    assert_eq!(w.rejected(), Err(Error::State));
    assert_eq!(w.finished(NotStarted), Err(Error::Invalid));
    w.finished(Succeeded).unwrap();
    revoked.store(true, Ordering::Release);
    assert_eq!(w.cleaned(), Err(Error::Denied));
    assert!(matches!(w.facts(), Err(Error::Denied)));
    revoked.store(false, Ordering::Release);
    w.cleaned().unwrap();
    assert_eq!(w.cleaned(), Err(Error::State));
    assert_eq!(
        w.facts().unwrap(),
        [Reserved, Dispatched, Started, Finished(Succeeded), Cleaned]
    );
}

#[tokio::test]
async fn pre_handoff_takeover_and_post_handoff_refusal_are_distinct() {
    for takeover in [true, false] {
        let home = tempfile::tempdir().unwrap();
        let mut h = Host::new(home.path()).unwrap();
        h.ui.takeover = takeover;
        let (book, permit) =
            Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
        assert!(matches!(
            Custody::open(h.site.clone(), h.proposal.job.clone(), |_| true),
            Err(Error::Busy)
        ));
        let mut product = ProductPort::default();
        assert_eq!(
            run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product)
                .await
                .unwrap_err(),
            Failure::Unresolved
        );
        assert_eq!(product.deliveries, usize::from(!takeover));
        let owner = h.owner().unwrap();
        if takeover {
            assert_eq!(
                book.recorder(h.owner().unwrap()).unwrap().not_delivered(),
                Err(Error::Busy)
            );
        }
        drop(h.writer);
        drop(book);
        let mut wrong = h.proposal.job.clone();
        wrong.plan = "other".into();
        assert!(matches!(
            Custody::open(h.site.clone(), wrong, |_| true),
            Err(Error::Stale)
        ));
        let reopened = Custody::open(h.site.clone(), h.proposal.job.clone(), |r| {
            r == Right::Record
        })
        .unwrap();
        let w = reopened.recorder(owner).unwrap();
        if takeover {
            assert_eq!(w.rejected(), Err(Error::State));
            w.not_delivered().unwrap();
            w.cleaned().unwrap();
            assert_eq!(
                w.facts().unwrap(),
                [Reserved, Finished(NotStarted), Cleaned]
            );
        } else {
            assert_eq!(w.not_delivered(), Err(Error::State));
            w.rejected().unwrap();
            w.cleaned().unwrap();
            assert_eq!(
                w.facts().unwrap(),
                [Reserved, Dispatched, Finished(NotStarted), Cleaned]
            );
        }
    }
}

#[tokio::test]
async fn no_online_result_until_original_cleanup() {
    for (clean, outcome) in [(true, Succeeded), (false, Succeeded), (true, Failed)] {
        let home = tempfile::tempdir().unwrap();
        let mut h = Host::new(home.path()).unwrap();
        let (book, permit) =
            Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
        let w = book.recorder(h.owner().unwrap()).unwrap();
        let job = || {
            w.started().map_err(|_| Failure::Unresolved)?;
            w.finished(outcome).map_err(|_| Failure::Unresolved)?;
            if clean {
                w.cleaned().map_err(|_| Failure::Unresolved)?;
            }
            Ok(())
        };
        let mut product = ProductPort {
            worker: Some(&job),
            ..Default::default()
        };
        let result = run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product).await;
        assert_eq!(product.deliveries, 1);
        let mut expected = vec![Reserved, Dispatched, Started, Finished(outcome)];
        if clean {
            expected.push(Cleaned);
        }
        assert_eq!(w.facts().unwrap(), expected);
        if clean && outcome == Succeeded {
            assert!(!result.unwrap().failed);
            assert!(matches!(
                h.writer.since(4).unwrap()[0].action,
                loushang::harness::Action::Result { failed: false, .. }
            ));
        } else {
            assert_eq!(result.unwrap_err(), Failure::Unresolved);
            assert!(h.writer.since(4).unwrap().is_empty());
        }
    }
}

#[tokio::test]
async fn queue_drift_and_refusal_never_issue_a_report() {
    for drift in [false, true] {
        let home = tempfile::tempdir().unwrap();
        let mut h = Host::new(home.path()).unwrap();
        h.ui.approve = false;
        if drift {
            h.proposal.job.base.inputs.as_mut().unwrap().digest[0] ^= 1;
        }
        let (book, permit) =
            Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
        let mut product = ProductPort::default();
        let result = run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product).await;
        if drift {
            assert_eq!(result.unwrap_err(), Failure::Storage);
        } else {
            assert!(result.unwrap().failed);
        }
        assert!(matches!(
            book.recorder(h.owner().unwrap()).unwrap().facts(),
            Err(Error::State)
        ));
        assert_eq!(product.deliveries, 0);
    }
}

#[tokio::test]
async fn no_writes_without_current_authority() {
    let home = tempfile::tempdir().unwrap();
    let mut h = Host::new(home.path()).unwrap();
    let denied = Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |r| r != Right::Record);
    assert!(matches!(denied, Err(Error::Denied)));
    let (book, permit) = Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
    let mut product = ProductPort::default();
    let _ = run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product).await;
    assert_eq!(product.deliveries, 1);
    assert!(matches!(h.writer.take_execution(), Err(Error::State)));
    drop(book);
    assert!(matches!(
        Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true),
        Err(Error::Conflict)
    ));
    assert!(matches!(
        Custody::open(h.site.clone(), h.proposal.job.clone(), |_| false),
        Err(Error::Denied)
    ));
    let read_only =
        Custody::open(h.site.clone(), h.proposal.job.clone(), |r| r == Right::Read).unwrap();
    assert!(matches!(
        read_only.recorder(h.owner().unwrap()),
        Err(Error::Denied)
    ));
}

#[tokio::test]
async fn first_permissions_drift() {
    let home = tempfile::tempdir().unwrap();
    let mut h = Host::new(home.path()).unwrap();
    let (book, permit) = Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
    let w = book.recorder(h.owner().unwrap()).unwrap();
    let execute = || complete(&w);
    let change = |impact: &mut Impact| {
        assert_eq!(impact.target, h.proposal.impact.target);
        impact.permissions = "写入和移除".into();
    };
    let mut product = ProductPort {
        worker: Some(&execute),
        change: Some(&change),
        ..Default::default()
    };
    assert_eq!(
        call_key(&product, &h.call).as_ref(),
        Some(&h.proposal.job.call)
    );
    let result = run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product).await;
    assert_eq!(product.deliveries, 0);
    assert_eq!(result.unwrap_err(), Failure::Policy);
    assert!(!h.ui.reviewed.is_cancelled());
    assert!(
        h.writer
            .since(2)
            .unwrap()
            .iter()
            .all(|e| matches!(e.action, Action::Finish { .. }))
    );
    assert_eq!(w.facts(), Err(Error::State));
}

#[tokio::test]
async fn version_summary_and_key_are_part_of_registration() {
    for field in ["version", "summary", "key"] {
        let home = tempfile::tempdir().unwrap();
        let mut h = Host::new(home.path()).unwrap();
        let mut product = ProductPort::default();
        match field {
            "version" => product.version = Some("two"),
            "summary" => h.proposal.summary = "打包".into(),
            _ => {
                let mut other = h.call.clone();
                other.id.push('2');
                h.proposal.job.call = call_key(&product, &other).unwrap();
            }
        }
        let (book, permit) =
            Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
        let result = run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product).await;
        assert_eq!(result.unwrap_err(), Failure::Policy);
        assert_eq!(product.deliveries, 0);
        assert!(!h.ui.reviewed.is_cancelled());
        assert_eq!(
            book.recorder(h.owner().unwrap()).unwrap().facts(),
            Err(Error::State)
        );
    }
}

fn access_after(ui: &Desk, change: &'static str) -> impl Fn(Right) -> bool + use<> {
    let reviewed = ui.reviewed.clone();
    let notified = ui.notified.clone();
    move |right| match (change, right) {
        ("record", Right::Record) => !reviewed.is_cancelled(),
        ("admit", Right::Admit) => !notified.is_cancelled(),
        _ => true,
    }
}

#[tokio::test]
async fn approval_does_not_override_late_changes() {
    for change in ["parameters", "record", "admit", "cancel"] {
        let home = tempfile::tempdir().unwrap();
        let mut h = Host::new(home.path()).unwrap();
        let notified = h.ui.notified.clone();
        let cancel = h.ui.cancel.clone();
        let (book, permit) = Custody::reserve(
            h.site.clone(),
            &h.proposal,
            &h.gate,
            access_after(&h.ui, change),
        )
        .unwrap();
        let w = book.recorder(h.owner().unwrap()).unwrap();
        let revise = |impact: &mut Impact| {
            if notified.is_cancelled() {
                match change {
                    "parameters" => impact.parameters = "第八项".into(),
                    "cancel" => cancel.cancel(),
                    _ => {}
                }
            }
        };
        let mut product = ProductPort {
            change: Some(&revise),
            ..Default::default()
        };
        let result = run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product).await;
        assert!(notified.is_cancelled());
        assert_eq!(product.deliveries, 0);
        assert_eq!(result.unwrap_err(), Failure::Unresolved);
        assert!(h.writer.since(4).unwrap().is_empty());
        if change == "record" {
            assert_eq!(w.facts(), Err(Error::Denied));
        } else {
            assert_eq!(w.facts().unwrap(), [Reserved]);
        }
    }
}

use loushang::harness::{
    Binding, HistoryCheckpoint,
    continuation::Head,
    custody::Job,
    execution_audit::{SessionRecord, Status},
    inputs::Checkpoint,
};
use std::{
    fs::{self, File},
    path::Path,
    process::{self, Command},
};

type Registration = (
    Binding,
    HistoryCheckpoint,
    Option<(String, u64, [u8; 32])>,
    String,
);

fn registration(root: &Path) -> Job {
    let bytes = fs::read(root.join("registration")).unwrap();
    let (binding, history, queue, call): Registration = serde_json::from_slice(&bytes).unwrap();
    let inputs = queue.map(|(identity, position, digest)| Checkpoint {
        identity,
        position,
        digest,
    });
    let base = Head {
        binding,
        history,
        inputs,
        source: "desk".into(),
        writer: 9,
    };
    Job {
        base,
        call,
        id: "request7".into(),
        executor: "archive".into(),
        plan: "plan-7".into(),
    }
}

fn saved(root: &Path) -> Custody {
    Custody::open(site(root), registration(root), |_| true).unwrap()
}

fn remember(root: &Path, job: &Job) {
    let base = &job.base;
    let queue = base
        .inputs
        .as_ref()
        .map(|q| (&q.identity, q.position, q.digest));
    let data = serde_json::to_vec(&(&base.binding, &base.history, queue, &job.call)).unwrap();
    fs::write(root.join("registration"), data).unwrap();
}

fn owner(root: &Path) -> File {
    File::open(site(root).owner).unwrap()
}

async fn child(root: &Path, cut: &str) -> ! {
    if cut == "lost" {
        assert_eq!(
            saved(root)
                .executor(owner(root))
                .unwrap()
                .settle("request7"),
            Ok(6)
        );
        process::exit(73);
    }
    let mut h = Host::with_queue(root, cut != "reserved").unwrap();
    remember(root, &h.proposal.job);
    let (book, permit) = Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
    if cut == "reserved" {
        h.ui.after = Some(Box::new(|| process::exit(73)))
    }
    let w = book.recorder(owner(root)).unwrap();
    let execute = || {
        if cut == "start" {
            w.started().unwrap()
        }
        process::exit(73)
    };
    let mut product = ProductPort {
        worker: Some(&execute),
        ..Default::default()
    };
    let _ = run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product).await;
    panic!("expected process exit at cut");
}

fn restart(root: &Path, cut: &str) {
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", std::thread::current().name().unwrap()])
        .env_clear()
        .env("CUSTODY_TEST_ROOT", root)
        .env("CUSTODY_TEST_CUT", cut)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(73))
}

#[tokio::test]
async fn restart_before_after_and_after_lost_reply() {
    if let Ok(cut) = std::env::var("CUSTODY_TEST_CUT") {
        child(
            Path::new(&std::env::var_os("CUSTODY_TEST_ROOT").unwrap()),
            &cut,
        )
        .await
    }
    for (cut, phase) in [
        ("reserved", Status::Reserved),
        ("fence", Status::Dispatched),
        ("start", Status::Started),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        restart(root, cut);
        let book = saved(root);
        let report = book.observer().lookup("request7").unwrap();
        assert_eq!(report.execution.executor, phase);
        assert_eq!(report.execution.session, SessionRecord::Approved);
        let signer = book.executor(owner(root)).unwrap();
        assert_eq!(signer.settle("request7"), Err(Error::State));
        assert_eq!(book.observer().lookup("request7").unwrap(), report);
        let history = site(root).sessions.join("session.json");
        let approval = fs::read(&history).unwrap();
        let worker = book.recorder(owner(root)).unwrap();
        let outcome = if cut == "reserved" {
            worker.not_delivered().unwrap();
            NotStarted
        } else if cut == "fence" {
            worker.rejected().unwrap();
            NotStarted
        } else {
            worker.finished(Succeeded).unwrap();
            Succeeded
        };
        assert_eq!(signer.settle("request7"), Err(Error::State));
        assert_eq!(
            book.observer()
                .lookup("request7")
                .unwrap()
                .execution
                .executor,
            Status::AwaitingCleanup(outcome)
        );
        assert_eq!(fs::read(&history).unwrap(), approval);
        worker.cleaned().unwrap();
        drop(book);
        restart(root, "lost");
        let again = saved(root);
        let evidence = again.observer().lookup("request7").unwrap();
        assert_eq!(evidence.execution.session, SessionRecord::Settled(outcome));
        assert_eq!(
            evidence.execution.executor,
            Status::ConfirmedCleanup(outcome)
        );
        assert_eq!(evidence.receipt, Some(6));
        let path = site(root).sessions.join("session.json");
        let before = fs::read(&path).unwrap();
        assert_eq!(
            again.executor(owner(root)).unwrap().settle("request7"),
            Ok(6)
        );
        assert_eq!(fs::read(path).unwrap(), before);
    }
}

#[tokio::test]
async fn online_result_is_not_signed_again() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut h = Host::new(root).unwrap();
    remember(root, &h.proposal.job);
    let (book, permit) = Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
    let w = book.recorder(owner(root)).unwrap();
    let execute = || complete(&w);
    let mut product = ProductPort {
        worker: Some(&execute),
        ..Default::default()
    };
    assert!(
        !run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product)
            .await
            .unwrap()
            .failed
    );
    assert_eq!(h.writer.since(4).unwrap()[0].op, "request7");
    drop(h);
    drop(book);
    let again = saved(root);
    let report = again.observer().lookup("request7").unwrap();
    assert_eq!(
        report.execution.session,
        SessionRecord::Online { failed: false }
    );
    assert_eq!(report.receipt, Some(5));
    assert_eq!(
        again.executor(owner(root)).unwrap().settle("request7"),
        Ok(5)
    );
    assert_eq!(again.observer().lookup("request7").unwrap(), report);
}

async fn interrupted(root: &Path, queued: bool) -> (Host, Custody) {
    let mut h = Host::with_queue(root, queued).unwrap();
    remember(root, &h.proposal.job);
    let (book, permit) = Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
    let mut product = ProductPort::default();
    assert_eq!(
        run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product)
            .await
            .unwrap_err(),
        Failure::Unresolved
    );
    assert_eq!(product.deliveries, 1);
    (h, book)
}

#[tokio::test]
async fn note_and_unexpected_queue_do_not_grant_settlement() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (mut host, book) = interrupted(root, false).await;
    let signer = book.executor(owner(root)).unwrap();
    let history = site(root).sessions.join("session.json");
    let old = fs::read(&history).unwrap();
    host.writer
        .apply(
            "note",
            Action::Note {
                note: "待核".into(),
            },
        )
        .unwrap();
    let report = book.observer().lookup("request7").unwrap();
    assert_eq!(
        report.execution.session,
        SessionRecord::Interrupted { noted: true }
    );
    assert_eq!(report.execution.executor, Status::Dispatched);
    assert_eq!(signer.settle("request7"), Err(Error::State));
    complete(&book.recorder(owner(root)).unwrap()).unwrap();
    assert_eq!(signer.settle("request7"), Err(Error::Busy));
    drop(host);
    let current = fs::read(&history).unwrap();
    fs::write(&history, old).unwrap();
    assert_eq!(signer.settle("request7"), Err(Error::Stale));
    fs::write(&history, current).unwrap();
    let queue = site(root).sessions.join("session.inputs");
    fs::write(&queue, b"unexpected").unwrap();
    assert_eq!(signer.settle("request7"), Err(Error::Stale));
    fs::remove_file(&queue).unwrap();
    assert_eq!(signer.settle("request7"), Ok(7));
}

#[tokio::test]
async fn original_objects_are_required_even_with_identical_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (host, book) = interrupted(root, true).await;
    drop(host);
    complete(&book.recorder(owner(root)).unwrap()).unwrap();
    let signer = book.executor(owner(root)).unwrap();
    for name in [
        "project",
        "sessions",
        "registry",
        "depot",
        "owner",
        "sessions/session.lock",
        "depot/claim",
        "registry/book",
    ] {
        let path = root.join(name);
        let old = root.join("saved");
        fs::rename(&path, &old).unwrap();
        assert!(signer.settle("request7").is_err());
        assert!(
            Command::new("cp")
                .arg("-a")
                .arg(&old)
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        assert!(matches!(
            signer.settle("request7"),
            Err(Error::Denied | Error::Stale)
        ));
        assert!(book.observer().lookup("request7").is_err());
        fs::rename(&path, root.join(format!("copy-{}", name.replace('/', "-")))).unwrap();
        fs::rename(&old, &path).unwrap();
        assert_eq!(book.observer().lookup("request7").unwrap().receipt, None);
    }
    assert_eq!(signer.settle("request7"), Ok(6));
}

#[tokio::test]
async fn copied_old_registry_bytes_cannot_replace_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (host, book) = interrupted(root, true).await;
    drop(host);
    let worker = book.recorder(owner(root)).unwrap();
    worker.started().unwrap();
    worker.finished(Failed).unwrap();
    worker.cleaned().unwrap();
    let signer = book.executor(owner(root)).unwrap();
    let registry = site(root).registry.join("book");
    let pending = fs::read(&registry).unwrap();
    assert_eq!(signer.settle("request7"), Ok(6));
    let committed = fs::read(&registry).unwrap();
    let history = site(root).sessions.join("session.json");
    let log = fs::read(&history).unwrap();
    fs::write(&registry, pending).unwrap();
    assert_eq!(book.observer().lookup("request7"), Err(Error::Stale));
    assert_eq!(signer.settle("request7"), Err(Error::Stale));
    assert_eq!(fs::read(&history).unwrap(), log);
    fs::write(&registry, committed).unwrap();
    assert_eq!(signer.settle("request7"), Ok(6));
    assert_eq!(
        book.observer()
            .lookup("request7")
            .unwrap()
            .execution
            .session,
        SessionRecord::Settled(Failed)
    );
}

#[tokio::test]
async fn original_worker_can_lose_access() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (host, book) = interrupted(root, true).await;
    complete(&book.recorder(owner(root)).unwrap()).unwrap();
    let alternate = tempfile::tempfile().unwrap();
    assert!(matches!(book.executor(alternate), Err(Error::Denied)));
    drop(book);
    drop(host.writer);
    let allow_settle = Arc::new(AtomicBool::new(true));
    let allow_read = Arc::new(AtomicBool::new(true));
    let settle = allow_settle.clone();
    let read = allow_read.clone();
    let live = Custody::open(host.site, host.proposal.job, move |right| match right {
        Right::Settle => settle.load(Ordering::Acquire),
        Right::Read => read.load(Ordering::Acquire),
        _ => true,
    })
    .unwrap();
    let signer = live.executor(owner(root)).unwrap();
    assert_eq!(signer.settle("different"), Err(Error::Stale));
    let reader = live.observer();
    assert_eq!(reader.lookup("request7").unwrap().receipt, None);
    allow_settle.store(false, Ordering::Release);
    assert_eq!(signer.settle("request7"), Err(Error::Denied));
    let unchanged = reader.lookup("request7").unwrap();
    assert_eq!(unchanged.receipt, None);
    assert!(matches!(
        unchanged.execution.session,
        SessionRecord::Interrupted { .. }
    ));
    allow_settle.store(true, Ordering::Release);
    assert_eq!(signer.settle("request7"), Ok(6));
    assert_eq!(reader.lookup("request7").unwrap().receipt, Some(6));
    allow_read.store(false, Ordering::Release);
    allow_settle.store(false, Ordering::Release);
    assert_eq!(reader.lookup("request7"), Err(Error::Denied));
    assert_eq!(reader.lookup("missing"), Err(Error::Denied));
    assert_eq!(signer.settle("request7"), Err(Error::Denied));
}

#[tokio::test]
async fn changed_claim_or_missing_registration_blocks_delivery() {
    for name in ["depot/claim", "registry/book"] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut h = Host::new(root).unwrap();
        let (book, permit) =
            Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
        let file = root.join(name);
        let saved = root.join("saved");
        let path = file.clone();
        let backup = saved.clone();
        h.ui.after = Some(Box::new(move || {
            if name == "registry/book" {
                fs::rename(&path, &backup).unwrap();
            } else {
                let original = fs::read_to_string(&path).unwrap();
                fs::write(&backup, &original).unwrap();
                fs::write(&path, original.replace("Reserved", "Started")).unwrap();
            }
        }));
        let mut product = ProductPort::default();
        assert_eq!(
            run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product)
                .await
                .unwrap_err(),
            Failure::Unresolved
        );
        assert_eq!(product.deliveries, 0);
        if name == "registry/book" {
            fs::rename(saved, file).unwrap();
        } else {
            fs::write(file, fs::read(saved).unwrap()).unwrap();
        }
        assert_eq!(
            book.observer()
                .lookup("request7")
                .unwrap()
                .execution
                .executor,
            Status::Reserved
        );
    }
}

#[tokio::test]
async fn original_queue_with_pending_input_is_preserved() {
    use loushang::harness::inputs::{Change, Lane, Request};
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut h = Host::new(root).unwrap();
    let base = h.writer.inputs().unwrap();
    let req = Request {
        id: "later".into(),
        operator: "desk".into(),
        change: Change::Submit {
            lane: Lane::FollowUp,
            text: "归档完成后核对".into(),
            configuration: "one".into(),
        },
    };
    h.writer.change_inputs(&base, req).unwrap();
    h.proposal.job.base.inputs = Some(h.writer.inputs().unwrap().checkpoint());
    let queue = h.site.sessions.join("session.inputs");
    let before = fs::read(&queue).unwrap();
    let (book, permit) = Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
    let mut product = ProductPort::default();
    assert_eq!(
        run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product)
            .await
            .unwrap_err(),
        Failure::Unresolved
    );
    drop(h);
    let recorder = book.recorder(owner(root)).unwrap();
    recorder.started().unwrap();
    recorder.finished(Cancelled).unwrap();
    recorder.cleaned().unwrap();
    let signer = book.executor(owner(root)).unwrap();
    let old = root.join("held");
    fs::rename(&queue, &old).unwrap();
    assert_eq!(signer.settle("request7"), Err(Error::Stale));
    fs::rename(&old, &queue).unwrap();
    assert_eq!(signer.settle("request7"), Ok(6));
    let status = book.observer().lookup("request7").unwrap();
    assert_eq!(status.receipt, Some(6));
    assert_eq!(status.execution.session, SessionRecord::Settled(Cancelled));
    assert_eq!(
        status.execution.executor,
        Status::ConfirmedCleanup(Cancelled)
    );
    assert_eq!(fs::read(queue).unwrap(), before);
}

#[tokio::test]
async fn exhausting_descriptors_does_not_change_authority() {
    if std::env::var_os("CUSTODY_LOW_LIMIT").is_none() {
        let status = Command::new("/bin/sh")
            .args(["-c", r#"ulimit -n 64 && exec "$1" --exact "$2""#, "test"])
            .arg(std::env::current_exe().unwrap())
            .arg(std::thread::current().name().unwrap())
            .env_clear()
            .env("CUSTODY_LOW_LIMIT", "1")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (host, book) = interrupted(root, false).await;
    drop(host);
    let prior = book.observer().lookup("request7").unwrap();
    drop(book);
    let allowed = Arc::new(AtomicBool::new(true));
    let active = allowed.clone();
    let book = Custody::open(site(root), registration(root), move |_| {
        active.load(Ordering::Acquire)
    })
    .unwrap();
    let mut held = vec![];
    while let Ok(file) = File::open("/dev/null") {
        assert!(held.len() < 64);
        held.push(file);
    }
    assert_eq!(
        File::open("/dev/null").unwrap_err().raw_os_error(),
        Some(24)
    );
    let observer = book.observer();
    allowed.store(false, Ordering::Release);
    assert_eq!(observer.lookup("request7"), Err(Error::Denied));
    allowed.store(true, Ordering::Release);
    assert_eq!(observer.lookup("request7"), Err(Error::Io));
    drop(held);
    assert_eq!(observer.lookup("request7").unwrap(), prior);
}

use std::os::unix::fs::{MetadataExt, PermissionsExt};

fn snapshot(path: &Path) -> (u64, Vec<u8>) {
    (path.metadata().unwrap().ino(), fs::read(path).unwrap())
}

// The old registry stays readable and retains its inode across a failed publication.
fn freeze_registry(root: &Path) -> (u64, Vec<u8>) {
    let registry = site(root).registry;
    fs::set_permissions(&registry, fs::Permissions::from_mode(0o500)).unwrap();
    snapshot(&registry.join("book"))
}

fn unfreeze_registry(root: &Path, before: (u64, Vec<u8>)) {
    let registry = site(root).registry;
    fs::set_permissions(&registry, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(snapshot(&registry.join("book")), before);
}

fn check_frozen(root: &Path, book: &Custody, expected: Error) {
    let w = book.recorder(owner(root)).unwrap();
    assert_eq!(w.facts().unwrap_err(), expected);
    assert_eq!(w.not_delivered().unwrap_err(), expected);
    assert_eq!(w.rejected().unwrap_err(), expected);
    assert_eq!(book.observer().lookup("request7").unwrap_err(), expected);
    assert_eq!(
        book.executor(owner(root)).unwrap().settle("request7"),
        Err(expected)
    );
}

async fn orphan(root: &Path) -> ! {
    let mut h = Host::new(root).unwrap();
    remember(root, &h.proposal.job);
    let (book, permit) = Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
    assert_eq!(book.observer().lookup("request7"), Err(Error::State));
    let before = freeze_registry(root);
    let mut product = ProductPort::default();
    let result = run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product).await;
    unfreeze_registry(root, before);
    assert_eq!(result.unwrap_err(), Failure::Unresolved);
    assert_eq!(product.deliveries, 0);
    assert!(!h.ui.notified.is_cancelled());
    assert!(matches!(
        h.writer.since(3).unwrap()[0].action,
        Action::Decide { approve: true, .. }
    ));
    assert!(matches!(h.writer.take_execution(), Err(Error::State)));
    assert!(h.site.depot.join("claim").is_file());
    assert!(h.gate.pending().unwrap());
    drop(h.writer);
    check_frozen(root, &book, Error::Conflict);
    process::exit(73)
}

async fn updated_claim(root: &Path) -> ! {
    let (host, book) = interrupted(root, false).await;
    drop(host);
    let worker = book.recorder(owner(root)).unwrap();
    let claim = site(root).depot.join("claim");
    let old = snapshot(&claim);
    let before = freeze_registry(root);
    assert_eq!(worker.started(), Err(Error::Io));
    unfreeze_registry(root, before);
    assert_ne!(old, snapshot(&claim));
    check_frozen(root, &book, Error::Stale);
    process::exit(73)
}

#[tokio::test]
async fn interrupted_publication_of_claim() {
    if let Ok(cut) = std::env::var("CUSTODY_TEST_CUT") {
        let root = std::env::var_os("CUSTODY_TEST_ROOT").unwrap();
        if cut == "update" {
            updated_claim(Path::new(&root)).await;
        }
        orphan(Path::new(&root)).await;
    }
    for (cut, expected) in [("update", Error::Stale), ("first", Error::Conflict)] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        restart(root, cut);
        let s = site(root);
        let files = [
            s.registry.join("book"),
            s.depot.join("claim"),
            s.sessions.join("session.json"),
        ];
        let before = files.each_ref().map(|p| snapshot(p));
        assert_eq!(
            Custody::open(s.clone(), registration(root), |_| true).err(),
            Some(expected)
        );
        let tmp = tempfile::tempdir().unwrap();
        let mut other = Host::new(tmp.path()).unwrap();
        other.proposal.job = registration(root);
        assert!(matches!(
            Custody::reserve(s, &other.proposal, &other.gate, |_| true),
            Err(Error::Conflict)
        ));
        assert_eq!(files.each_ref().map(|p| snapshot(p)), before);
    }
}

// Commit Result or Settled normally. Only the subsequent independent receipt fails.
async fn online_without_receipt(root: &Path) -> ! {
    let mut h = Host::new(root).unwrap();
    remember(root, &h.proposal.job);
    let (book, permit) = Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
    let worker = book.recorder(owner(root)).unwrap();
    let before = std::sync::OnceLock::new();
    let execute = || {
        complete(&worker)?;
        before.set(freeze_registry(root)).unwrap();
        Ok(())
    };
    let mut product = ProductPort {
        worker: Some(&execute),
        ..Default::default()
    };
    let result = run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product).await;
    assert_eq!(product.deliveries, 1);
    assert_eq!(result.unwrap_err(), Failure::Unresolved);
    assert!(h.gate.pending().unwrap());
    unfreeze_registry(root, before.into_inner().unwrap());
    drop(h.writer);
    check_frozen(root, &book, Error::Stale);
    process::exit(73)
}

async fn settled_without_receipt(root: &Path) -> ! {
    let (host, book) = interrupted(root, true).await;
    drop(host);
    complete(&book.recorder(owner(root)).unwrap()).unwrap();
    let signer = book.executor(owner(root)).unwrap();
    let before = freeze_registry(root);
    assert_eq!(signer.settle("request7"), Err(Error::Io));
    unfreeze_registry(root, before);
    check_frozen(root, &book, Error::Stale);
    process::exit(73)
}

#[tokio::test]
async fn interrupted_publication_of_receipt() {
    if let Ok(cut) = std::env::var("CUSTODY_TEST_CUT") {
        let root = std::env::var_os("CUSTODY_TEST_ROOT").unwrap();
        if cut == "online" {
            online_without_receipt(Path::new(&root)).await;
        }
        settled_without_receipt(Path::new(&root)).await;
    }
    for cut in ["online", "settled"] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        restart(root, cut);
        let s = site(root);
        let view =
            loushang::harness::Session::inspect(&s.sessions, &registration(root).base.binding)
                .unwrap()
                .unwrap();
        let committed = view.find("request7").unwrap();
        if cut == "online" {
            assert_eq!(committed.sequence, 5);
            assert!(matches!(
                committed.action,
                Action::Result { failed: false, .. }
            ));
        } else {
            assert_eq!(committed.sequence, 6);
            assert!(matches!(
                committed.action,
                Action::Settled {
                    outcome: Succeeded,
                    ..
                }
            ));
        }
        let files = [
            s.registry.join("book"),
            s.depot.join("claim"),
            s.sessions.join("session.json"),
        ];
        let before = files.each_ref().map(|p| snapshot(p));
        let book = saved(root);
        check_frozen(root, &book, Error::Stale);
        assert_eq!(files.each_ref().map(|p| snapshot(p)), before);
    }
}
