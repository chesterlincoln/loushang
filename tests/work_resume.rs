//! 独立受信宿主夹具，测试仅走公开 API。位置、执行者和报告原库分别可故障。
#![cfg(target_os = "linux")]
use loushang::harnesswork::{
    Error as W,
    attempts::*,
    custody::{
        Ack, Error as S, Journal, Key, load,
        resume::{Error as E, *},
    },
    lifecycle::*,
    rebuild::*,
    *,
};
use std::{
    cell::Cell,
    fs::{self, File},
    os::unix::fs::PermissionsExt,
    rc::Rc,
};
fn work() -> WorkId {
    WorkId {
        scope: Scope {
            product: "clinic".into(),
            workspace: "north".into(),
        },
        id: "catalog".into(),
    }
}
fn origin() -> Origin {
    Origin {
        store: "main".into(),
        session: "a".into(),
        branch: "active".into(),
    }
}
fn admission() -> Admission {
    Admission {
        operation: "new".into(),
        work: work(),
        target: "check".into(),
        revision: 3,
        batch: "one".into(),
        method: "verify".into(),
        method_revision: 8,
        binding: "assignment".into(),
        steps: ["make", "review"]
            .map(|s| Step {
                id: s.into(),
                role: s.into(),
            })
            .to_vec(),
        origins: vec![origin()],
    }
}
fn attempt() -> Attempt {
    Attempt {
        operation: "make".into(),
        step: "make".into(),
        actor: "maker".into(),
        effect: "generate".into(),
        subject: None,
    }
}
fn command(op: &str, action: Action) -> Command {
    Command {
        operation: op.into(),
        actor: "owner".into(),
        action,
    }
}
fn control(op: &str, action: Action) -> Update {
    Update::Control(command(op, action))
}
fn source() -> Source {
    Source {
        work: work(),
        origin: origin(),
        position: 48,
        version: "r9".into(),
    }
}
fn link() -> Update {
    Update::Link(Link {
        operation: "source".into(),
        step: "make".into(),
        source: source(),
    })
}
fn artifact() -> Artifact {
    Artifact {
        id: "sheet".into(),
        version: "v4".into(),
    }
}
fn observation() -> Observation {
    Observation {
        source: source(),
        attempt: 2,
        actor: "maker".into(),
        effect: "generate".into(),
        subject: None,
        result: ObservationResult::Produced(artifact()),
    }
}
fn settlement() -> Settlement {
    Settlement {
        attempt: 2,
        actor: "maker".into(),
        step: "make".into(),
        effect: "generate".into(),
        subject: None,
        dispatch: Some(3),
        cancel: None,
        result: Disposition::Finished(Box::new(observation())),
    }
}
#[derive(Clone)]
struct Host {
    key: Key,
    original: Admission,
    anchor: Result<Mark, Issue>,
    proof: Result<Settlement, Issue>,
    report: Result<Observation, Issue>,
    review: Option<Observation>,
    access: Rc<Cell<bool>>,
    execute: Rc<Cell<bool>>,
    closing: Decision,
    now: Artifact,
    calls: Rc<Cell<u32>>,
    interrupt: bool,
    revoke_on_sync: bool,
}
impl Host {
    fn new(key: &Key) -> Self {
        Self {
            key: key.clone(),
            original: admission(),
            anchor: Err(Issue::Missing),
            proof: Ok(settlement()),
            report: Ok(observation()),
            review: None,
            access: Rc::new(Cell::new(true)),
            execute: Rc::new(Cell::new(true)),
            closing: Decision::CancelSettled,
            now: artifact(),
            calls: Rc::new(Cell::new(0)),
            interrupt: false,
            revoke_on_sync: false,
        }
    }
    fn original<T>(&self, value: T) -> Original<T> {
        Original {
            work: self.key.work.clone(),
            ledger: self.key.ledger,
            value,
        }
    }
}
impl ArchiveReader for Host {
    fn admission(&self, _: &WorkId) -> Result<Original<Admission>, Issue> {
        Ok(self.original(self.original.clone()))
    }
    fn read(&self, s: &Source) -> Result<Original<Observation>, Issue> {
        if let Some(v) = &self.review
            && s == &v.source
        {
            return Ok(self.original(v.clone()));
        }
        Ok(self.original(self.report.clone()?))
    }
    fn current(&self, _: &WorkId) -> Result<Original<Artifact>, Issue> {
        Ok(self.original(self.now.clone()))
    }
}
impl Authority for Host {
    fn anchor(&self, _: &Key) -> Result<Mark, Issue> {
        self.anchor.clone()
    }
    fn authorize(&self, _: &Mark, _: &[Entry], u: Option<&Update>) -> Result<(), Issue> {
        assert!(!self.interrupt || u.is_none(), "controlled unwind");
        if !self.access.get() {
            return Err(Issue::Denied);
        }
        if self.revoke_on_sync && u.is_none() {
            self.access.set(false);
        }
        Ok(())
    }
    fn settled(&self, _: &Key, _: u64) -> Result<Original<Settlement>, Issue> {
        Ok(self.original(self.proof.clone()?))
    }
    fn certify(&self, h: &Receipt, c: &Command) -> Result<Certificate, Issue> {
        self.calls.set(self.calls.get() + 1);
        if matches!(c.action, Action::Dispatch(_) | Action::Resume) && !self.execute.get() {
            return Err(Issue::Denied);
        }
        Ok(Certificate {
            head: h.clone(),
            command: c.clone(),
            id: "current".into(),
            decision: if c.action == Action::Close {
                self.closing
            } else {
                Decision::Ready
            },
        })
    }
}
impl Reader for Host {
    fn read(&self, _: &Source) -> Result<Proof, Issue> {
        Err(Issue::Unsupported)
    }
    fn current(&self, _: &WorkId) -> Result<Artifact, Issue> {
        Err(Issue::Unsupported)
    }
}
impl Supervisor for Host {
    fn certify(&self, h: &Receipt, c: &Command) -> Result<Certificate, Issue> {
        Authority::certify(self, h, c)
    }
}
struct Case {
    root: tempfile::TempDir,
    data: File,
    index: File,
    key: Key,
    floor: Mark,
    head: Mark,
}
fn stored(j: &mut Journal, b: &Ledger, h: &Receipt) -> Mark {
    let Ack::Stored(m) = j.append(b, h).unwrap() else {
        panic!("expected first confirmation")
    };
    m
}
impl Case {
    fn new(n: u64) -> Self {
        let root = tempfile::tempdir().unwrap();
        let dirs = ["data", "index"].map(|name| {
            let p = root.path().join(name);
            fs::create_dir(&p).unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(0o700)).unwrap();
            File::open(p).unwrap()
        });
        let [data, index] = dirs;
        let mut b = Ledger::new(work().scope).unwrap();
        let key = Key {
            ledger: b.archive_id(),
            work: work(),
        };
        let mut j = Journal::reserve(&mut b, &key, &data, &index).unwrap();
        let mut h = b.accept(admission()).unwrap();
        let floor = stored(&mut j, &b, &h);
        let mut head = floor.clone();
        let e = Evidence::new(Host::new(&key));
        for i in 1..=n {
            h = if i == 2 {
                b.attempt(&h, attempt(), &e).unwrap()
            } else {
                let c = match i {
                    1 => command("start", Action::Start),
                    3 => command("send", Action::Dispatch(h.clone())),
                    _ => unreachable!(),
                };
                let Change::Applied(r) = b.control(&h, c, &e).unwrap() else {
                    unreachable!()
                };
                r
            };
            head = stored(&mut j, &b, &h);
        }
        Self {
            root,
            data,
            index,
            key,
            floor,
            head,
        }
    }
    fn host(&self) -> Host {
        Host {
            anchor: Ok(self.floor.clone()),
            ..Host::new(&self.key)
        }
    }
    fn open(&self, host: Host) -> Result<Writer<Host>, E> {
        Writer::open(
            &self.key,
            &self.floor,
            &self.head,
            &self.data,
            &self.index,
            host,
        )
    }
    fn cold(&self) -> Readback {
        load(&self.key, Some(&self.floor), &self.data, &self.index).unwrap()
    }
    fn bytes(&self) -> [Vec<u8>; 2] {
        ["data", "index"].map(|n| fs::read(self.root.path().join(n).join("work.v1")).unwrap())
    }
}
fn push(w: &mut Writer<Host>, u: Update) -> Result<Mark, E> {
    w.append(&w.mark().clone(), u)
}
fn report(w: &Writer<Host>) -> Update {
    Update::Report(Report {
        operation: "record".into(),
        attempt: w.find("make").unwrap(),
        link: w.find("source").unwrap(),
    })
}
const DENIED: E = E::Work(W::Evidence(Issue::Denied));

#[test]
fn cold_history_alone_or_admission_without_activation_cannot_take_control() {
    let c = Case::new(0);
    assert_eq!(c.open(c.host()).err(), Some(E::Work(W::Phase)));
    let c = Case::new(1);
    let before = c.bytes();
    let host = c.host();
    host.access.set(false);
    assert_eq!(c.open(host).err(), Some(DENIED));
    let mut host = c.host();
    host.original.revision += 1;
    assert_eq!(c.open(host).err(), Some(E::Work(W::Mismatch)));
    let mut host = c.host();
    host.key.ledger[0] ^= 1;
    assert_eq!(
        c.open(host).err(),
        Some(E::Work(W::Evidence(Issue::Corrupt)))
    );
    assert_eq!(before, c.bytes());
}
#[test]
fn exclusive_tail_must_still_equal_selection_and_floor_must_be_confirmed() {
    let mut c = Case::new(1);
    let mut w = c.open(c.host()).unwrap();
    assert_eq!(c.open(c.host()).err(), Some(E::Store(S::Busy)));
    assert_eq!(load(&c.key, None, &c.data, &c.index).err(), Some(S::Busy));
    let pause = push(&mut w, control("pause", Action::Pause)).unwrap();
    drop(w);
    assert_eq!(c.open(c.host()).err(), Some(E::Store(S::Stale)));
    c.head = pause;
    c.floor.digest[0] ^= 1;
    assert_eq!(c.open(c.host()).err(), Some(E::Store(S::Conflict)));
    c.floor = c.head.clone();
    c.floor.sequence += 1;
    assert_eq!(c.open(c.host()).err(), Some(E::Store(S::Behind)));
    c.floor = c.head.clone();
    c.floor.work.id = "other".into();
    assert_eq!(c.open(c.host()).err(), Some(E::Store(S::Foreign)));
}
#[test]
fn original_executor_unknown_or_wrong_no_mutation() {
    let c = Case::new(3);
    let before = c.bytes();
    for issue in [
        Issue::Missing,
        Issue::TimedOut,
        Issue::Denied,
        Issue::Unconfirmed,
    ] {
        let mut host = c.host();
        host.proof = Err(issue);
        assert_eq!(c.open(host).err(), Some(E::Work(W::Evidence(issue))));
    }
    for x in [
        Settlement {
            dispatch: None,
            ..settlement()
        },
        Settlement {
            actor: "other".into(),
            ..settlement()
        },
        Settlement {
            effect: "old".into(),
            ..settlement()
        },
        Settlement {
            cancel: Some(4),
            ..settlement()
        },
        Settlement {
            subject: Some(1),
            ..settlement()
        },
    ] {
        let mut host = c.host();
        host.proof = Ok(x);
        assert_eq!(c.open(host).err(), Some(E::Work(W::Mismatch)));
    }
    assert_eq!(before, c.bytes());
    assert!(matches!(
        c.cold().view().unwrap().progress(),
        Progress::Pending(_)
    ));
}
#[test]
fn no_second_handoff_even_if_first_dispatch_never_arrived() {
    let c = Case::new(3);
    for result in [
        Disposition::NeverStarted,
        Disposition::Finished(Box::new(observation())),
    ] {
        let mut host = c.host();
        host.proof = Ok(Settlement {
            result,
            ..settlement()
        });
        let mut w = c.open(host.clone()).unwrap();
        let old = w.find("make").unwrap();
        assert_eq!(
            push(&mut w, control("send", Action::Dispatch(old.clone()))),
            Err(E::Work(W::Conflict))
        );
        assert_eq!(
            push(&mut w, control("again", Action::Dispatch(old))),
            Err(E::Work(W::Phase))
        );
        assert_eq!(
            push(&mut w, control("seal", Action::Close)),
            Err(E::Work(W::Phase))
        );
        assert_eq!(
            push(
                &mut w,
                Update::Attempt(Attempt {
                    effect: "other".into(),
                    operation: "again".into(),
                    ..attempt()
                })
            ),
            Err(E::Work(W::Phase))
        );
        assert_eq!(host.calls.get(), 0);
    }
}
#[test]
fn unstarted_requires_positive_proof_fresh_control_and_execution_approval() {
    let mut c = Case::new(2);
    let mut host = c.host();
    host.proof = Ok(Settlement {
        dispatch: None,
        ..settlement()
    });
    assert_eq!(c.open(host.clone()).err(), Some(E::Work(W::Mismatch)));
    host.proof = Ok(Settlement {
        dispatch: None,
        result: Disposition::NeverStarted,
        ..settlement()
    });
    let mut w = c.open(host.clone()).unwrap();
    let old = w.find("make").unwrap();
    host.access.set(false);
    assert_eq!(push(&mut w, control("p", Action::Pause)), Err(DENIED));
    host.access.set(true);
    c.head = push(&mut w, control("p", Action::Pause)).unwrap();
    drop(w);
    let mut w = c.open(host.clone()).unwrap();
    let intent = w.find("make").unwrap();
    assert_ne!(old, intent);
    assert_eq!(
        push(&mut w, control("send", Action::Dispatch(intent.clone()))),
        Err(E::Work(W::Phase))
    );
    host.execute.set(false);
    assert_eq!(push(&mut w, control("resume", Action::Resume)), Err(DENIED));
    host.execute.set(true);
    push(&mut w, control("resume", Action::Resume)).unwrap();
    assert_eq!(
        push(&mut w, control("send", Action::Dispatch(old))),
        Err(E::Work(W::Phase))
    );
    host.execute.set(false);
    assert_eq!(
        push(&mut w, control("send", Action::Dispatch(intent.clone()))),
        Err(DENIED)
    );
    host.execute.set(true);
    let mark = push(&mut w, control("send", Action::Dispatch(intent.clone()))).unwrap();
    assert_eq!(mark.sequence, 5);
    assert_eq!(
        push(&mut w, control("again", Action::Dispatch(intent))),
        Err(E::Work(W::Phase))
    );
    drop(w);
    assert_eq!(c.cold().mark(), &mark);
}
#[test]
fn stale_original_receipt_rejected_after_relock_and_no_reused_effect_or_position() {
    let mut c = Case::new(3);
    let old = c.cold().find("make").unwrap().clone();
    let mut w = c.open(c.host()).unwrap();
    push(&mut w, link()).unwrap();
    let wrong = Update::Report(Report {
        operation: "record".into(),
        attempt: old,
        link: w.find("source").unwrap(),
    });
    assert_eq!(push(&mut w, wrong), Err(E::Work(W::Foreign)));
    let r = report(&w);
    c.head = push(&mut w, r.clone()).unwrap();
    drop(w);
    let mut w = c.open(c.host()).unwrap();
    assert_eq!(push(&mut w, r), Err(E::Work(W::Conflict)));
    assert_eq!(
        push(
            &mut w,
            Update::Attempt(Attempt {
                operation: "other".into(),
                ..attempt()
            })
        ),
        Err(E::Work(W::Conflict))
    );
    assert_eq!(
        push(
            &mut w,
            Update::Link(Link {
                operation: "alt".into(),
                source: source(),
                step: "make".into()
            })
        ),
        Err(E::Work(W::Conflict))
    );
    assert_eq!(w.history().len(), 6);
}
#[test]
fn settlement_is_not_the_source_report_and_old_reports_are_rechecked() {
    let mut c = Case::new(3);
    let mut w = c.open(c.host()).unwrap();
    c.head = push(&mut w, link()).unwrap();
    drop(w);
    for (rs, err) in [
        (Err(Issue::Missing), Issue::Missing),
        (
            Ok(Observation {
                result: ObservationResult::Failed(Failure::Input),
                ..observation()
            }),
            Issue::Corrupt,
        ),
    ] {
        let mut host = c.host();
        host.report = rs;
        let mut w = c.open(host).unwrap();
        let r = report(&w);
        assert_eq!(push(&mut w, r), Err(E::Work(W::Evidence(err))));
        assert!(w.find("record").is_none());
    }
    let mut w = c.open(c.host()).unwrap();
    let r = report(&w);
    c.head = push(&mut w, r).unwrap();
    drop(w);
    let mut host = c.host();
    host.report = Err(Issue::Missing);
    assert_eq!(
        c.open(host).err(),
        Some(E::Work(W::Evidence(Issue::Missing)))
    );
    let mut host = c.host();
    host.report = Ok(Observation {
        effect: "alien".into(),
        ..observation()
    });
    assert_eq!(c.open(host).err(), Some(E::Work(W::Mismatch)));
}
#[test]
fn outdated_blocks_review_but_not_cancel_and_four_event_seal() {
    let mut c = Case::new(3);
    let mut w = c.open(c.host()).unwrap();
    push(&mut w, link()).unwrap();
    let r = report(&w);
    c.head = push(&mut w, r).unwrap();
    drop(w);
    let mut host = c.host();
    host.now.version = "changed".into();
    let mut w = c.open(host.clone()).unwrap();
    let review = Attempt {
        subject: w.find("record"),
        actor: "reviewer".into(),
        step: "review".into(),
        effect: "review".into(),
        operation: "check".into(),
    };
    assert_eq!(
        push(&mut w, Update::Attempt(review)),
        Err(E::Work(W::Outdated))
    );
    c.head = push(&mut w, control("cancel", Action::Cancel)).unwrap();
    drop(w);
    let mut w = c.open(host).unwrap();
    c.head = push(&mut w, control("seal", Action::Close)).unwrap();
    assert_eq!(c.head.sequence, 10);
    drop(w);
    let cold = c.cold();
    assert_eq!(cold.mark(), &c.head);
    assert_eq!(
        cold.view().unwrap().lifecycle().phase,
        Phase::Terminal(Outcome::Cancelled)
    );
    assert_eq!(c.open(c.host()).err(), Some(E::Work(W::Phase)));
}
#[test]
fn loss_of_custody_hides_unconfirmed_memory_and_fences_writer() {
    let c = Case::new(1);
    let mut w = c.open(c.host()).unwrap();
    c.index
        .set_permissions(fs::Permissions::from_mode(0o710))
        .unwrap();
    assert_eq!(
        push(&mut w, control("pause", Action::Pause)),
        Err(E::Store(S::Unconfirmed))
    );
    assert_eq!(w.mark(), &c.head);
    assert!(w.find("pause").is_none());
    assert_eq!(w.history().len(), 2);
    c.index
        .set_permissions(fs::Permissions::from_mode(0o700))
        .unwrap();
    assert_eq!(
        push(&mut w, control("pause", Action::Pause)),
        Err(E::Store(S::Fenced))
    );
    drop(w);
    assert_eq!(c.cold().mark(), &c.head);
}
#[test]
fn unwind_fences_and_tail_damage_never_repairs() {
    let c = Case::new(1);
    let mut host = c.host();
    host.interrupt = true;
    let mut w = c.open(host).unwrap();
    let x = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        push(&mut w, control("pause", Action::Pause))
    }));
    assert!(x.is_err());
    assert_eq!(
        push(&mut w, control("pause", Action::Pause)),
        Err(E::Store(S::Fenced))
    );
    drop(w);
    let file = c.root.path().join("index/work.v1");
    let f = File::options().write(true).open(&file).unwrap();
    f.set_len(f.metadata().unwrap().len() - 1).unwrap();
    let damaged = c.bytes();
    assert_eq!(c.open(c.host()).err(), Some(E::Store(S::Incomplete)));
    assert_eq!(c.bytes(), damaged);
}

#[test]
fn child_writer_reopens_original_identity_persists_failure_and_exits_without_drop() {
    const MODE: &str = "HW06_TEST_CHILD";
    if std::env::var_os(MODE).is_some() {
        let (ledger, low, high): ([u8; 16], [u8; 32], [u8; 32]) =
            serde_json::from_slice(&fs::read("association").unwrap()).unwrap();
        let key = Key {
            ledger,
            work: work(),
        };
        let floor = Mark {
            ledger,
            work: work(),
            sequence: 0,
            digest: low,
        };
        let actual = Mark {
            ledger,
            work: work(),
            sequence: 3,
            digest: high,
        };
        let data = File::open("data").unwrap();
        let index = File::open("index").unwrap();
        let mut host = Host::new(&key);
        host.anchor = Ok(floor.clone());
        let obs = Observation {
            result: ObservationResult::Failed(Failure::Execution),
            ..observation()
        };
        host.proof = Ok(Settlement {
            result: Disposition::Finished(Box::new(obs.clone())),
            ..settlement()
        });
        host.report = Ok(obs);
        host.closing = Decision::Settled;
        let mut w = Writer::open(&key, &floor, &actual, &data, &index, host).unwrap();
        assert_eq!(w.append(&floor, link()), Err(E::Store(S::Stale)));
        push(&mut w, link()).unwrap();
        let r = report(&w);
        push(&mut w, r).unwrap();
        let sealed = push(&mut w, control("done", Action::Close)).unwrap();
        assert_eq!(sealed.sequence, 9);
        std::process::exit(0);
    }
    let c = Case::new(3);
    fs::write(
        c.root.path().join("association"),
        serde_json::to_vec(&(c.key.ledger, c.floor.digest, c.head.digest)).unwrap(),
    )
    .unwrap();
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "child_writer_reopens_original_identity_persists_failure_and_exits_without_drop",
        ])
        .env(MODE, "1")
        .current_dir(c.root.path())
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "{}",
        String::from_utf8_lossy(&child.stdout)
    );
    let read = load(&c.key, Some(&c.head), &c.data, &c.index).unwrap();
    assert_eq!(read.mark().ledger, c.key.ledger);
    assert_eq!(read.find("done").unwrap().sequence(), 9);
    assert!(matches!(
        read.view().unwrap().progress(),
        Progress::Observed(_, Finding::Failed(Failure::Execution))
    ));
    assert_eq!(
        read.view().unwrap().lifecycle().phase,
        Phase::Terminal(Outcome::Failed)
    );
    assert_eq!(read.history().iter().filter(|e|matches!(e.event(),Event::Controlled(r) if matches!(r.command.action,Action::Dispatch(_)))).count(),1);
}

#[test]
fn cancellation_position_and_stopped_proof_bind_after_restart() {
    let mut c = Case::new(3);
    let mut host = c.host();
    host.proof = Ok(Settlement {
        result: Disposition::NeverStarted,
        ..settlement()
    });
    let mut w = c.open(host.clone()).unwrap();
    c.head = push(&mut w, control("cancel", Action::Cancel)).unwrap();
    drop(w);
    assert_eq!(c.open(host.clone()).err(), Some(E::Work(W::Mismatch)));
    host.proof = Ok(Settlement {
        result: Disposition::NeverStarted,
        cancel: Some(4),
        ..settlement()
    });
    let mut w = c.open(host.clone()).unwrap();
    c.head = push(&mut w, link()).unwrap();
    let r = report(&w);
    assert_eq!(push(&mut w, r), Err(E::Work(W::Evidence(Issue::Corrupt))));
    drop(w);
    for (cancel, dispatched) in [(3, true), (4, false), (4, true)] {
        host.report = Ok(Observation {
            result: ObservationResult::Stopped { cancel, dispatched },
            ..observation()
        });
        let mut w = c.open(host.clone()).unwrap();
        let r = report(&w);
        if cancel == 4 && dispatched {
            push(&mut w, r).unwrap();
            push(&mut w, control("seal", Action::Close)).unwrap();
        } else {
            assert_eq!(push(&mut w, r), Err(E::Work(W::Mismatch)));
        }
    }
    assert_eq!(
        c.cold().view().unwrap().lifecycle().phase,
        Phase::Terminal(Outcome::Cancelled)
    );
}
#[test]
fn rejects_future_cancellation_at_takeover() {
    let c = Case::new(3);
    let before = c.bytes();
    let mut host = c.host();
    let invalid = Observation {
        result: ObservationResult::Stopped {
            cancel: 4,
            dispatched: true,
        },
        ..observation()
    };
    host.proof = Ok(Settlement {
        result: Disposition::Finished(Box::new(invalid.clone())),
        ..settlement()
    });
    host.report = Ok(invalid);
    match c.open(host) {
        Err(E::Work(W::Mismatch)) => (),
        Err(err) => panic!("unexpected error {err:?}"),
        Ok(mut w) => {
            assert_eq!(
                push(&mut w, control("late", Action::Cancel))
                    .unwrap()
                    .sequence,
                4
            );
            push(&mut w, link()).unwrap();
            let r = report(&w);
            push(&mut w, r).unwrap();
            push(&mut w, control("seal", Action::Close)).unwrap();
            drop(w);
            let cold = c.cold();
            panic!(
                "future cancellation accepted at 3, later sealed at {} with {:?}",
                cold.mark().sequence,
                cold.view().unwrap().lifecycle().phase
            )
        }
    }
    assert_eq!(before, c.bytes());
    assert_eq!(c.cold().mark(), &c.head);
    assert!(c.open(c.host()).is_ok());
}

#[test]
fn rejects_occupied_position_with_different_version_at_takeover() {
    let mut c = Case::new(3);
    let mut w = c.open(c.host()).unwrap();
    c.head = push(&mut w, link()).unwrap();
    drop(w);
    let before = c.bytes();
    let mut host = c.host();
    let invalid = Observation {
        source: Source {
            version: "r10".into(),
            ..source()
        },
        ..observation()
    };
    host.proof = Ok(Settlement {
        result: Disposition::Finished(Box::new(invalid.clone())),
        ..settlement()
    });
    host.report = Ok(invalid);
    match c.open(host) {
        Err(E::Work(W::Mismatch)) => (),
        Err(err) => panic!("unexpected error {err:?}"),
        Ok(mut w) => {
            let r = report(&w);
            let report_error = push(&mut w, r).unwrap_err();
            let link_error = push(
                &mut w,
                Update::Link(Link {
                    operation: "replacement".into(),
                    step: "make".into(),
                    source: Source {
                        version: "r10".into(),
                        ..source()
                    },
                }),
            )
            .unwrap_err();
            panic!(
                "position 48 r9 accepted with r10 settlement, report={report_error:?}, link={link_error:?}"
            )
        }
    }
    assert_eq!(before, c.bytes());
    assert_eq!(c.cold().mark(), &c.head);
    assert!(c.open(c.host()).is_ok());
}

fn settled_host(c: &Case, obs: Observation, cancel: Option<u64>) -> Host {
    Host {
        proof: Ok(Settlement {
            cancel,
            result: Disposition::Finished(Box::new(obs.clone())),
            ..settlement()
        }),
        report: Ok(obs),
        ..c.host()
    }
}
fn assert_refused(c: &Case, host: Host, error: E) {
    let before = c.bytes();
    assert_eq!(c.open(host).err(), Some(error));
    assert_eq!(before, c.bytes());
    assert_eq!(c.cold().mark(), &c.head);
}
fn note(op: &str, pos: u64, step: &str) -> Update {
    Update::Link(Link {
        operation: op.into(),
        step: step.into(),
        source: Source {
            position: pos,
            ..source()
        },
    })
}

#[test]
fn visible_bytes_cannot_replace_independent_anchor_or_clear_media_failure() {
    let c = Case::new(3);
    for issue in [Issue::Missing, Issue::Unconfirmed, Issue::TimedOut] {
        let mut host = c.host();
        host.anchor = Err(issue);
        assert_refused(&c, host, E::Work(W::Evidence(issue)));
    }
    let mut host = c.host();
    host.anchor = Ok(c.head.clone());
    assert_refused(&c, host, E::Work(W::Mismatch));
    let mut host = c.host();
    let mut wrong = c.floor.clone();
    wrong.digest[4] ^= 1;
    host.anchor = Ok(wrong);
    assert_refused(&c, host, E::Work(W::Mismatch));
}

#[test]
fn refused_source_or_wrong_result_shape_does_not_reach_writer() {
    let c = Case::new(3);
    for src in [
        Source {
            position: 0,
            ..source()
        },
        Source {
            version: "".into(),
            ..source()
        },
        Source {
            version: "w".repeat(129),
            ..source()
        },
        Source {
            origin: Origin {
                branch: "missing".into(),
                ..origin()
            },
            ..source()
        },
    ] {
        assert_refused(
            &c,
            settled_host(
                &c,
                Observation {
                    source: src,
                    ..observation()
                },
                None,
            ),
            E::Work(W::Mismatch),
        );
    }
    for result in [
        ObservationResult::Produced(Artifact {
            id: "".into(),
            ..artifact()
        }),
        ObservationResult::Produced(Artifact {
            version: "z".repeat(129),
            ..artifact()
        }),
        ObservationResult::Checked {
            artifact: artifact(),
            verdict: Verdict::Passed,
        },
    ] {
        assert_refused(
            &c,
            settled_host(
                &c,
                Observation {
                    result,
                    ..observation()
                },
                None,
            ),
            E::Work(W::Mismatch),
        );
    }
}

#[test]
fn source_claim_blocks_duplicates_and_out_of_order_but_reuses_exact_older_handoff() {
    let mut c = Case::new(3);
    let mut w = c.open(c.host()).unwrap();
    assert_eq!(
        push(&mut w, note("wrong", 48, "review")),
        Err(E::Work(W::Mismatch))
    );
    assert_eq!(
        push(&mut w, note("ahead", 49, "make")),
        Err(E::Work(W::Mismatch))
    );
    push(&mut w, note("before", 45, "make")).unwrap();
    push(&mut w, link()).unwrap();
    c.head = push(&mut w, note("after", 49, "make")).unwrap();
    drop(w);
    let mut w = c.open(c.host()).unwrap();
    let r = report(&w);
    let mark = push(&mut w, r).unwrap();
    assert_eq!(mark.sequence, 7);
    drop(w);
    let cold = c.cold();
    assert!(
        matches!(cold.history()[7].event(),Event::Reported(report,Finding::Produced(_)) if report.link.sequence()==5)
    );
}
#[test]
fn earlier_link_before_dispatch_wrong_step_or_skipped_position_are_not_reportable() {
    let mut c = Case::new(2);
    let mut host = c.host();
    host.proof = Ok(Settlement {
        dispatch: None,
        result: Disposition::NeverStarted,
        ..settlement()
    });
    let mut w = c.open(host).unwrap();
    push(&mut w, link()).unwrap();
    let send = control("first", Action::Dispatch(w.find("make").unwrap()));
    c.head = push(&mut w, send).unwrap();
    drop(w);
    let mut host = c.host();
    host.proof = Ok(Settlement {
        dispatch: Some(4),
        ..settlement()
    });
    assert_refused(&c, host, E::Work(W::Mismatch));
    for (pos, step) in [(48, "review"), (49, "make")] {
        let mut c = Case::new(3);
        let mut host = c.host();
        host.proof = Ok(Settlement {
            result: Disposition::NeverStarted,
            ..settlement()
        });
        let mut w = c.open(host).unwrap();
        c.head = push(&mut w, note("annotation", pos, step)).unwrap();
        drop(w);
        assert_refused(&c, c.host(), E::Work(W::Mismatch));
    }
}

#[test]
fn stopped_requires_prior_cancel_and_later_link_ordinary_late_result_is_valid() {
    for prior in [true, false] {
        let mut c = Case::new(3);
        let mut w = c.open(c.host()).unwrap();
        if prior {
            push(&mut w, link()).unwrap();
        }
        let cancel = push(&mut w, control("abort", Action::Cancel)).unwrap();
        c.head = if prior {
            cancel.clone()
        } else {
            push(&mut w, link()).unwrap()
        };
        drop(w);
        let n = cancel.sequence;
        let stop = |id, sent| Observation {
            result: ObservationResult::Stopped {
                cancel: id,
                dispatched: sent,
            },
            ..observation()
        };
        for obs in [stop(n, false), stop(n + 1, true)] {
            assert_refused(&c, settled_host(&c, obs, Some(n)), E::Work(W::Mismatch));
        }
        let stopped = settled_host(&c, stop(n, true), Some(n));
        let valid = if prior {
            assert_refused(&c, stopped, E::Work(W::Mismatch));
            settled_host(&c, observation(), Some(n))
        } else {
            stopped
        };
        let mut w = c.open(valid).unwrap();
        let r = report(&w);
        push(&mut w, r).unwrap();
        push(&mut w, control("end", Action::Close)).unwrap();
        drop(w);
        assert_eq!(
            c.cold().view().unwrap().lifecycle().phase,
            Phase::Terminal(Outcome::Cancelled)
        );
    }
}

#[test]
fn independent_review_binding_rechecks_prior_report_and_rejects_different_artifact() {
    let mut c = Case::new(3);
    let mut w = c.open(c.host()).unwrap();
    push(&mut w, link()).unwrap();
    let r = report(&w);
    push(&mut w, r).unwrap();
    let review = Attempt {
        operation: "review".into(),
        actor: "auditor".into(),
        step: "review".into(),
        effect: "verify".into(),
        subject: w.find("record"),
    };
    push(&mut w, Update::Attempt(review)).unwrap();
    let send = control("verify", Action::Dispatch(w.find("review").unwrap()));
    c.head = push(&mut w, send).unwrap();
    drop(w);
    let make_host = |result| {
        let obs = Observation {
            attempt: 6,
            actor: "auditor".into(),
            effect: "verify".into(),
            subject: Some(5),
            source: Source {
                position: 50,
                ..source()
            },
            result,
        };
        let proof = Settlement {
            attempt: 6,
            step: "review".into(),
            actor: "auditor".into(),
            effect: "verify".into(),
            subject: Some(5),
            dispatch: Some(7),
            cancel: None,
            result: Disposition::Finished(Box::new(obs.clone())),
        };
        Host {
            proof: Ok(proof),
            review: Some(obs),
            closing: Decision::Settled,
            ..c.host()
        }
    };
    let passed = |a| ObservationResult::Checked {
        artifact: a,
        verdict: Verdict::Passed,
    };
    for wrong in [
        ObservationResult::Produced(artifact()),
        passed(Artifact {
            version: "replaced".into(),
            ..artifact()
        }),
    ] {
        assert_refused(&c, make_host(wrong), E::Work(W::Mismatch));
    }
    let mut w = c.open(make_host(passed(artifact()))).unwrap();
    push(&mut w, note("review-source", 50, "review")).unwrap();
    let r = Report {
        operation: "reviewed".into(),
        attempt: w.find("review").unwrap(),
        link: w.find("review-source").unwrap(),
    };
    let m = push(&mut w, Update::Report(r)).unwrap();
    drop(w);
    let mut host = make_host(passed(artifact()));
    host.report = Err(Issue::Missing);
    c.head = m;
    assert_refused(&c, host.clone(), E::Work(W::Evidence(Issue::Missing)));
    host.report = Ok(observation());
    let mut w = c.open(host).unwrap();
    push(&mut w, control("seal", Action::Close)).unwrap();
    drop(w);
    assert_eq!(
        c.cold().view().unwrap().lifecycle().phase,
        Phase::Terminal(Outcome::Completed)
    );
}

#[test]
fn revoked_between_precheck_and_handoff_is_refused() {
    let c = Case::new(1);
    let mut host = c.host();
    host.revoke_on_sync = true;
    assert_refused(&c, host, DENIED);
}
