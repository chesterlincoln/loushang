//! 补充单工作接管边界。各项使用自有临时目录和合成的独立宿主。
#![cfg(target_os = "linux")]
#[path = "../examples/work_custody_support/mod.rs"]
mod sample;
use loushang::harnesswork::{
    Error as Work,
    attempts::*,
    custody::{
        Ack, Error as Store, Journal, Key, load,
        resume::{Error as E, *},
    },
    lifecycle::*,
    rebuild::*,
    *,
};
use sample::inventory;
use std::{cell::RefCell, collections::BTreeMap, fs::File, rc::Rc, time::Instant};

#[derive(Clone)]
struct Owner {
    admission: Admission,
    anchor: Mark,
    settlement: Option<Settlement>,
    reports: Rc<RefCell<BTreeMap<u64, Observation>>>,
}
impl Owner {
    fn new(anchor: Mark) -> Self {
        Self {
            anchor,
            admission: inventory(),
            settlement: None,
            reports: Default::default(),
        }
    }
    fn original<T>(&self, value: T) -> Original<T> {
        Original {
            ledger: self.anchor.ledger,
            work: inventory().work,
            value,
        }
    }
}
impl ArchiveReader for Owner {
    fn admission(&self, _: &WorkId) -> Result<Original<Admission>, Issue> {
        Ok(self.original(self.admission.clone()))
    }
    fn read(&self, s: &Source) -> Result<Original<Observation>, Issue> {
        self.reports
            .borrow()
            .get(&s.position)
            .cloned()
            .map(|o| self.original(o))
            .ok_or(Issue::Missing)
    }
    fn current(&self, _: &WorkId) -> Result<Original<Artifact>, Issue> {
        Err(Issue::Missing)
    }
}
impl Authority for Owner {
    fn anchor(&self, _: &Key) -> Result<Mark, Issue> {
        Ok(self.anchor.clone())
    }
    fn authorize(&self, _: &Mark, _: &[Entry], _: Option<&Update>) -> Result<(), Issue> {
        Ok(())
    }
    fn settled(&self, _: &Key, _: u64) -> Result<Original<Settlement>, Issue> {
        self.settlement
            .clone()
            .map(|v| self.original(v))
            .ok_or(Issue::Unconfirmed)
    }
    fn certify(&self, h: &Receipt, c: &Command) -> Result<Certificate, Issue> {
        Ok(Certificate {
            head: h.clone(),
            command: c.clone(),
            id: "owner".into(),
            decision: if c.action == Action::Close {
                Decision::CancelSettled
            } else {
                Decision::Ready
            },
        })
    }
}
impl Reader for Owner {
    fn read(&self, _: &Source) -> Result<Proof, Issue> {
        Err(Issue::Missing)
    }
    fn current(&self, _: &WorkId) -> Result<Artifact, Issue> {
        Err(Issue::Missing)
    }
}
impl Supervisor for Owner {
    fn certify(&self, h: &Receipt, c: &Command) -> Result<Certificate, Issue> {
        Authority::certify(self, h, c)
    }
}
struct Case {
    root: tempfile::TempDir,
    data: File,
    index: File,
    key: Key,
    owner: Owner,
}
fn command(op: &str, action: Action) -> Command {
    Command {
        operation: op.into(),
        actor: "manager".into(),
        action,
    }
}
impl Case {
    fn new() -> Self {
        Self::from_admission(inventory())
    }
    fn from_admission(admission: Admission) -> Self {
        let (root, data, index) = sample::locations().unwrap();
        let mut book = Ledger::new(inventory().work.scope).unwrap();
        let key = Key {
            ledger: book.archive_id(),
            work: inventory().work,
        };
        let mut j = Journal::reserve(&mut book, &key, &data, &index).unwrap();
        let first = book.accept(admission.clone()).unwrap();
        let Ack::Stored(anchor) = j.append(&book, &first).unwrap() else {
            panic!()
        };
        let mut owner = Owner::new(anchor);
        owner.admission = admission;
        let Change::Applied(head) = book
            .control(
                &first,
                command("start", Action::Start),
                &Evidence::new(owner.clone()),
            )
            .unwrap()
        else {
            panic!()
        };
        let Ack::Stored(mark) = j.append(&book, &head).unwrap() else {
            panic!()
        };
        owner.anchor = mark;
        Self {
            root,
            data,
            index,
            key,
            owner,
        }
    }
    fn open(&self) -> Writer<Owner> {
        self.try_open().unwrap()
    }
    fn try_open(&self) -> Result<Writer<Owner>, E> {
        Writer::open(
            &self.key,
            &self.owner.anchor,
            &self.owner.anchor,
            &self.data,
            &self.index,
            self.owner.clone(),
        )
    }
    fn push(&mut self, w: &mut Writer<Owner>, change: Update) -> Receipt {
        self.owner.anchor = w.append(&self.owner.anchor, change).unwrap();
        w.history().last().unwrap().receipt().clone()
    }
    fn act(&mut self, w: &mut Writer<Owner>, a: Action) -> Receipt {
        self.push(
            w,
            Update::Control(command(&format!("c{}", w.mark().sequence), a)),
        )
    }
    fn cold(&self) -> Readback {
        load(&self.key, Some(&self.owner.anchor), &self.data, &self.index).unwrap()
    }
}
fn attempt(n: u64) -> Attempt {
    Attempt {
        operation: format!("intent-{n}"),
        step: "count".into(),
        actor: "counter".into(),
        effect: format!("count-{n}"),
        subject: None,
    }
}
fn source(n: u64) -> Source {
    Source {
        work: inventory().work,
        origin: inventory().origins[0].clone(),
        position: n,
        version: "r1".into(),
    }
}
fn link(n: u64) -> Update {
    Update::Link(Link {
        operation: format!("source-{n}"),
        source: source(n),
        step: "count".into(),
    })
}
fn observation(n: u64, intent: &Receipt, pos: u64, result: ObservationResult) -> Observation {
    Observation {
        attempt: intent.sequence(),
        source: source(pos),
        actor: "counter".into(),
        effect: attempt(n).effect,
        subject: None,
        result,
    }
}
fn settled(
    n: u64,
    intent: &Receipt,
    dispatch: Option<u64>,
    cancel: Option<u64>,
    result: Disposition,
) -> Settlement {
    Settlement {
        attempt: intent.sequence(),
        actor: "counter".into(),
        effect: attempt(n).effect,
        step: "count".into(),
        subject: None,
        dispatch,
        cancel,
        result,
    }
}
#[test]
fn cancellation_before_dispatch_uses_real_stop_and_no_handoff() {
    let mut c = Case::new();
    let mut w = c.open();
    let intent = c.push(&mut w, Update::Attempt(attempt(1)));
    let cancel = c.act(&mut w, Action::Cancel).sequence();
    drop(w);
    c.owner.settlement = Some(settled(
        1,
        &intent,
        None,
        Some(cancel),
        Disposition::NeverStarted,
    ));
    let mut w = c.open();
    let result = ObservationResult::Stopped {
        cancel,
        dispatched: false,
    };
    c.owner
        .reports
        .borrow_mut()
        .insert(9, observation(1, &intent, 9, result));
    let link = c.push(&mut w, link(9));
    let report = Report {
        operation: "stop".into(),
        attempt: w.find("intent-1").unwrap(),
        link,
    };
    c.push(&mut w, Update::Report(report));
    c.act(&mut w, Action::Close);
    drop(w);
    let cold = c.cold();
    assert_eq!(
        cold.view().unwrap().lifecycle().phase,
        Phase::Terminal(Outcome::Cancelled)
    );
    assert!(cold.history().iter().all(|e| !matches!(e.event(),Event::Controlled(r) if matches!(r.command.action,Action::Dispatch(_)))));
}

// 完整规模需要逐笔同步两次。普通回归保留小规模重启路径。
#[test]
fn full_history_reopens_without_resetting_capacity() {
    let max = std::env::var("HW06_MAX_EVENTS").as_deref() == Ok("1");
    let (pauses, attempts, links) = if max { (64, 128, 16384u64) } else { (2, 3, 10) };
    let started = Instant::now();
    let mut c = Case::new();
    let mut w = c.open();
    for _ in 0..pauses {
        c.act(&mut w, Action::Pause);
        c.act(&mut w, Action::Resume);
    }
    drop(w);
    let mut w = c.open();
    if max {
        assert_eq!(
            w.append(
                &c.owner.anchor,
                Update::Control(command("extra", Action::Pause))
            ),
            Err(E::Work(Work::Capacity))
        );
    }
    for n in 1..attempts {
        let intent = c.push(&mut w, Update::Attempt(attempt(n)));
        c.act(&mut w, Action::Dispatch(intent.clone()));
        let value = observation(n, &intent, n, ObservationResult::Failed(Failure::Input));
        c.owner.reports.borrow_mut().insert(n, value);
        let handoff = c.push(&mut w, link(n));
        c.push(
            &mut w,
            Update::Report(Report {
                operation: format!("report-{n}"),
                attempt: intent,
                link: handoff,
            }),
        );
    }
    let intent = c.push(&mut w, Update::Attempt(attempt(attempts)));
    let sent = c.act(&mut w, Action::Dispatch(intent.clone())).sequence();
    let pos = links + 10;
    let result = observation(
        attempts,
        &intent,
        pos,
        ObservationResult::Failed(Failure::Execution),
    );
    c.owner.settlement = Some(settled(
        attempts,
        &intent,
        Some(sent),
        None,
        Disposition::Finished(Box::new(result.clone())),
    ));
    c.owner.reports.borrow_mut().insert(pos, result);
    drop(w);
    let mut w = c.open();
    let begin = Instant::now();
    for n in attempts..links {
        c.push(&mut w, link(n));
    }
    let elapsed = begin.elapsed();
    drop(w);
    let begin = Instant::now();
    let mut w = c.open();
    let reopen = begin.elapsed();
    assert_eq!(
        w.history()
            .iter()
            .filter(|e| matches!(e.event(), Event::Linked(_)))
            .count() as u64,
        links - 1
    );
    if max {
        assert_eq!(
            w.append(&c.owner.anchor, link(links)),
            Err(E::Work(Work::Capacity))
        );
    }
    c.push(&mut w, link(pos));
    drop(w);
    let mut w = c.open();
    if max {
        assert_eq!(
            w.append(&c.owner.anchor, link(pos + 1)),
            Err(E::Work(Work::Capacity))
        );
    }
    let report = Report {
        operation: "last".into(),
        attempt: w.find(&format!("intent-{attempts}")).unwrap(),
        link: w.find(&format!("source-{pos}")).unwrap(),
    };
    c.push(&mut w, Update::Report(report));
    drop(w);
    c.owner.settlement = None;
    let mut w = c.open();
    if max {
        assert_eq!(
            w.append(&c.owner.anchor, Update::Attempt(attempt(129))),
            Err(E::Work(Work::Capacity))
        );
    }
    c.act(&mut w, Action::Cancel);
    c.act(&mut w, Action::Close);
    drop(w);
    let now = Instant::now();
    let cold = c.cold();
    let cold_time = now.elapsed();
    let events = cold.history().len();
    assert_eq!(
        cold.view().unwrap().lifecycle().phase,
        Phase::Terminal(Outcome::Cancelled)
    );
    assert_eq!(events as u64, 7 + links + 3 * attempts + 2 * pauses);
    if max {
        assert_eq!(events, 16903)
    }
    println!(
        "events={events} links={links} pauses={pauses} attempts={attempts} ordinary={} ordinary_ms={} reopen_ms={} cold_ms={} total_ms={}",
        links - attempts,
        elapsed.as_millis(),
        reopen.as_millis(),
        cold_time.as_millis(),
        started.elapsed().as_millis()
    );
}

#[test]
fn other_process_cannot_take_active_writer_then_can_after_drop() {
    const CHILD: &str = "HW06_CUSTODY_PROBE";
    if let Ok(mode) = std::env::var(CHILD) {
        let (ledger, digest): ([u8; 16], [u8; 32]) =
            serde_json::from_slice(&std::fs::read("identity").unwrap()).unwrap();
        let key = Key {
            work: inventory().work,
            ledger,
        };
        let anchor = Mark {
            work: key.work.clone(),
            ledger,
            digest,
            sequence: 1,
        };
        let data = File::open("data").unwrap();
        let control = File::open("control").unwrap();
        let result = Writer::open(
            &key,
            &anchor,
            &anchor,
            &data,
            &control,
            Owner::new(anchor.clone()),
        );
        if mode == "busy" {
            assert_eq!(result.err(), Some(E::Store(Store::Busy)));
            assert_eq!(
                load(&key, Some(&anchor), &data, &control).err(),
                Some(Store::Busy)
            );
        } else {
            let mut w = result.unwrap();
            let pause = Update::Control(command("take", Action::Pause));
            assert_eq!(w.append(&anchor, pause).unwrap().sequence, 2);
        }
        return;
    }
    let c = Case::new();
    let writer = c.open();
    std::fs::write(
        c.root.path().join("identity"),
        serde_json::to_vec(&(c.key.ledger, c.owner.anchor.digest)).unwrap(),
    )
    .unwrap();
    let probe = |mode: &str| {
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "other_process_cannot_take_active_writer_then_can_after_drop",
            ])
            .env(CHILD, mode)
            .current_dir(c.root.path())
            .output()
            .unwrap();
        assert!(
            child.status.success(),
            "{}",
            String::from_utf8_lossy(&child.stdout)
        );
        assert!(String::from_utf8_lossy(&child.stdout).contains("1 passed"));
    };
    probe("busy");
    drop(writer);
    probe("acquire");
    assert_eq!(c.cold().view().unwrap().lifecycle().phase, Phase::Paused);
}

#[test]
fn reserve_requires_reopenable_owner_modes() {
    use std::os::unix::fs::MetadataExt;
    const MASK: &str = "HW06_RESERVE_MASK";
    if let Ok(mask) = std::env::var(MASK) {
        let data = File::open("data").unwrap();
        let control = File::open("control").unwrap();
        let mut book = Ledger::new(inventory().work.scope).unwrap();
        let key = Key {
            ledger: book.archive_id(),
            work: inventory().work,
        };
        let reserved = Journal::reserve(&mut book, &key, &data, &control);
        let metadata = std::fs::metadata("control/work.v1").unwrap();
        let actual = metadata.mode() & 0o777;
        println!(
            "mask={mask} mode={actual:04o} result={:?}",
            reserved.as_ref().err()
        );
        assert_eq!(actual, 0o600 & !u32::from_str_radix(&mask, 8).unwrap());
        if mask != "0077" {
            assert_eq!(reserved.err(), Some(Store::Unconfirmed));
            assert_eq!(metadata.len(), 0);
            assert!(!std::path::Path::new("data/work.v1").try_exists().unwrap());
            return;
        }
        let mut journal = reserved.unwrap();
        let first = book.accept(inventory()).unwrap();
        let Ack::Stored(anchor) = journal.append(&book, &first).unwrap() else {
            panic!()
        };
        let owner = Owner::new(anchor);
        let Change::Applied(head) = book
            .control(
                &first,
                command("start", Action::Start),
                &Evidence::new(owner.clone()),
            )
            .unwrap()
        else {
            panic!()
        };
        let Ack::Stored(mark) = journal.append(&book, &head).unwrap() else {
            panic!()
        };
        drop(journal);
        let cold = load(&key, Some(&mark), &data, &control).unwrap();
        assert_eq!(cold.history().len(), 2);
        let mut writer = Writer::open(
            &key,
            &mark,
            cold.mark(),
            &data,
            &control,
            Owner::new(mark.clone()),
        )
        .unwrap();
        let pause = Update::Control(command("pause", Action::Pause));
        let paused = writer.append(&mark, pause).unwrap();
        drop(writer);
        let cold = load(&key, Some(&paused), &data, &control).unwrap();
        assert_eq!(cold.view().unwrap().lifecycle().phase, Phase::Paused);
        for path in ["data/work.v1", "control/work.v1"] {
            let mode = std::fs::metadata(path).unwrap().mode() & 0o777;
            assert_eq!(mode, 0o600);
            println!("{path} after resume={mode:04o}");
        }
        return;
    }
    // 仅子进程在 exec 前改变掩码。父进程预先建立私有目录。
    let mut failures = Vec::new();
    for mask in ["0200", "0400", "0600", "0077"] {
        let (root, _, _) = sample::locations().unwrap();
        let child = std::process::Command::new("/bin/sh")
            .args(["-ec", r#"umask "$1"; exec "$2" --exact reserve_requires_reopenable_owner_modes --nocapture"#, "reserve", mask])
            .arg(std::env::current_exe().unwrap())
            .env(MASK, mask)
            .current_dir(root.path())
            .output().unwrap();
        let log = String::from_utf8_lossy(&child.stdout);
        println!("{log}{}", String::from_utf8_lossy(&child.stderr));
        if !child.status.success() || !log.contains("1 passed") {
            failures.push(mask);
        }
    }
    assert!(failures.is_empty(), "masks: {failures:?}");
}

#[test]
fn competing_origins_and_failure_recheck() {
    let max = std::env::var("HW06_MAX_EVENTS").as_deref() == Ok("1");
    for occupied in if max { &[16383, 16384][..] } else { &[4][..] } {
        let mut admission = inventory();
        let other = Origin {
            branch: "night".into(),
            ..admission.origins[0].clone()
        };
        admission.origins.push(other.clone());
        let mut c = Case::from_admission(admission);
        let mut w = c.open();
        let first = c.push(&mut w, Update::Attempt(attempt(1)));
        c.act(&mut w, Action::Dispatch(first.clone()));
        let failed = observation(1, &first, 1, ObservationResult::Failed(Failure::Input));
        c.owner.reports.borrow_mut().insert(1, failed.clone());
        let handoff = c.push(&mut w, link(1));
        c.push(
            &mut w,
            Update::Report(Report {
                operation: "first-report".into(),
                attempt: first,
                link: handoff,
            }),
        );
        drop(w);
        // 重新取得原失败证据前不得续写，拒绝不能更动两侧字节。
        let bytes = || {
            ["data/work.v1", "control/work.v1"]
                .map(|p| std::fs::read(c.root.path().join(p)).unwrap())
        };
        let before = bytes();
        c.owner.reports.borrow_mut().remove(&1);
        assert_eq!(
            c.try_open().err(),
            Some(E::Work(Work::Evidence(Issue::Missing)))
        );
        assert_eq!(bytes(), before);
        c.owner.reports.borrow_mut().insert(1, failed);
        let mut w = c.open();
        let second = c.push(&mut w, Update::Attempt(attempt(2)));
        let dispatch = c.act(&mut w, Action::Dispatch(second.clone())).sequence();
        // 此时原执行结果尚未知。构造宿主未正确预留交接额度的历史。
        for n in 2..=*occupied {
            c.push(&mut w, link(n));
        }
        drop(w);
        let pos = 20000;
        let result = observation(
            2,
            &second,
            pos,
            ObservationResult::Failed(Failure::Execution),
        );
        c.owner.settlement = Some(settled(
            2,
            &second,
            Some(dispatch),
            None,
            Disposition::Finished(Box::new(result)),
        ));
        let bytes = || {
            ["data/work.v1", "control/work.v1"]
                .map(|p| std::fs::read(c.root.path().join(p)).unwrap())
        };
        let before = bytes();
        if *occupied == 16384 {
            assert_eq!(c.try_open().err(), Some(E::Work(Work::Capacity)));
            assert_eq!(bytes(), before);
            println!("links={occupied} refused takeover without mutation");
        } else {
            let mut w = c.open();
            let mut other_source = source(1);
            other_source.origin = other;
            let competing = Update::Link(Link {
                operation: "other".into(),
                source: other_source,
                step: "count".into(),
            });
            if max {
                assert_eq!(
                    w.append(&c.owner.anchor, competing),
                    Err(E::Work(Work::Capacity))
                );
                assert_eq!(bytes(), before);
                println!("links={occupied} last slot protected across origins");
            } else {
                c.push(&mut w, competing);
            }
            c.push(&mut w, link(pos));
        }
    }
}
#[test]
fn never_started_before_dispatch_enforces_cancel_and_link_order() {
    for early_link in [true, false] {
        let mut c = Case::new();
        let mut w = c.open();
        let intent = c.push(&mut w, Update::Attempt(attempt(1)));
        if early_link {
            c.push(&mut w, link(9));
        }
        let cancel = c.act(&mut w, Action::Cancel).sequence();
        drop(w);
        c.owner.settlement = Some(settled(
            1,
            &intent,
            None,
            Some(cancel),
            Disposition::NeverStarted,
        ));
        let mut w = c.open();
        if !early_link {
            c.push(&mut w, link(9));
        }
        let pos = w.history().len();
        let report = Report {
            operation: "deny".into(),
            attempt: w.find("intent-1").unwrap(),
            link: w.find("source-9").unwrap(),
        };
        for value in [
            ObservationResult::Produced(Artifact {
                id: "sheet".into(),
                version: "v4".into(),
            }),
            ObservationResult::Stopped {
                cancel: cancel + 1,
                dispatched: false,
            },
            ObservationResult::Stopped {
                cancel,
                dispatched: true,
            },
            ObservationResult::Failed(Failure::Execution),
        ] {
            let evidence = observation(1, &intent, 9, value.clone());
            c.owner.reports.borrow_mut().insert(9, evidence);
            let actual = w.append(&c.owner.anchor, Update::Report(report.clone()));
            let expected = if matches!(value, ObservationResult::Stopped { .. }) {
                Work::Mismatch
            } else {
                Work::Phase
            };
            assert_eq!(actual, Err(E::Work(expected)));
            assert_eq!(w.history().len(), pos);
        }
        c.owner.reports.borrow_mut().insert(
            9,
            observation(
                1,
                &intent,
                9,
                ObservationResult::Stopped {
                    cancel,
                    dispatched: false,
                },
            ),
        );
        let res = w.append(&c.owner.anchor, Update::Report(report));
        assert_eq!(res.is_ok(), !early_link);
        assert_eq!(w.history().len(), pos + usize::from(!early_link));
        drop(w);
        assert_eq!(c.cold().history().len(), pos + usize::from(!early_link));
    }
}
#[test]
fn before_and_after_a_reserved_link_remain_in_order() {
    let mut c = Case::new();
    let mut w = c.open();
    let intent = c.push(&mut w, Update::Attempt(attempt(1)));
    let sent = c.act(&mut w, Action::Dispatch(intent.clone())).sequence();
    c.push(&mut w, link(5));
    drop(w);
    let obs = observation(
        1,
        &intent,
        10,
        ObservationResult::Produced(Artifact {
            id: "sheet".into(),
            version: "v4".into(),
        }),
    );
    c.owner.settlement = Some(settled(
        1,
        &intent,
        Some(sent),
        None,
        Disposition::Finished(Box::new(obs.clone())),
    ));
    c.owner.reports.borrow_mut().insert(10, obs);
    let mut w = c.open();
    c.push(&mut w, link(7));
    assert_eq!(
        w.append(&c.owner.anchor, link(11)),
        Err(E::Work(Work::Mismatch))
    );
    let exact = c.push(&mut w, link(10));
    c.push(&mut w, link(11));
    drop(w);
    let mut w = c.open();
    let report = Report {
        operation: "confirm".into(),
        attempt: w.find("intent-1").unwrap(),
        link: w.find("source-10").unwrap(),
    };
    assert_eq!(report.link.sequence(), exact.sequence());
    c.push(&mut w, Update::Report(report));
    drop(w);
    let cold = c.cold();
    assert!(
        matches!(cold.history().last().unwrap().event(), Event::Reported(r,Finding::Produced(_)) if r.link.sequence()==exact.sequence())
    );
}
#[test]
fn position_scope_is_entire_origin_including_session() {
    for name in ["same", "session", "branch"] {
        let mut admission = inventory();
        let mut prior = admission.origins[0].clone();
        match name {
            "session" => prior.session.push_str("-earlier"),
            "branch" => prior.branch.push_str("-earlier"),
            _ => {}
        }
        if name != "same" {
            admission.origins.push(prior.clone());
        }
        let mut c = Case::from_admission(admission);
        let mut w = c.open();
        let intent = c.push(&mut w, Update::Attempt(attempt(1)));
        let sent = c.act(&mut w, Action::Dispatch(intent.clone())).sequence();
        c.push(
            &mut w,
            Update::Link(Link {
                operation: "earlier".into(),
                source: Source {
                    origin: prior,
                    ..source(49)
                },
                step: "count".into(),
            }),
        );
        drop(w);
        let obs = observation(
            1,
            &intent,
            48,
            ObservationResult::Failed(Failure::Execution),
        );
        c.owner.settlement = Some(settled(
            1,
            &intent,
            Some(sent),
            None,
            Disposition::Finished(Box::new(obs.clone())),
        ));
        c.owner.reports.borrow_mut().insert(48, obs);
        let old = c.cold().history().len();
        if name == "same" {
            assert_eq!(c.try_open().err(), Some(E::Work(Work::Mismatch)));
            assert_eq!(c.cold().history().len(), old);
            continue;
        }
        let mut w = c.open();
        let handoff = c.push(&mut w, link(48));
        let report = Report {
            operation: "confirmed".into(),
            attempt: w.find("intent-1").unwrap(),
            link: handoff,
        };
        c.push(&mut w, Update::Report(report));
        drop(w);
        let cold = c.cold();
        assert_eq!(cold.history().len(), old + 2);
        assert!(matches!(
            cold.history().last().unwrap().event(),
            Event::Reported(_, Finding::Failed(Failure::Execution))
        ));
    }
}

#[test]
fn fresh_dispatch_after_reopen_selects_new_authoritative_result() {
    for kind in ["produced", "failed", "cancel"] {
        let mut c = Case::new();
        let mut w = c.open();
        let intent = c.push(&mut w, Update::Attempt(attempt(1)));
        drop(w);
        c.owner.settlement = Some(settled(1, &intent, None, None, Disposition::NeverStarted));
        let mut w = c.open();
        let first = w.find("intent-1").unwrap();
        let before = c.push(&mut w, link(1));
        let made = ObservationResult::Produced(Artifact {
            id: "sheet".into(),
            version: "v4".into(),
        });
        c.owner
            .reports
            .borrow_mut()
            .insert(1, observation(1, &intent, 1, made.clone()));
        assert_eq!(
            w.append(
                &c.owner.anchor,
                Update::Report(Report {
                    operation: "early".into(),
                    attempt: first.clone(),
                    link: before
                })
            ),
            Err(E::Work(Work::Phase))
        );
        let dispatch = c.act(&mut w, Action::Dispatch(first)).sequence();
        let (result, cancel) = match kind {
            "produced" => (made, None),
            "failed" => (ObservationResult::Failed(Failure::Execution), None),
            _ => {
                let cancel = c.act(&mut w, Action::Cancel).sequence();
                (
                    ObservationResult::Stopped {
                        cancel,
                        dispatched: true,
                    },
                    Some(cancel),
                )
            }
        };
        drop(w);
        let observed = observation(1, &intent, 2, result);
        c.owner.settlement = Some(settled(
            1,
            &intent,
            Some(dispatch),
            cancel,
            Disposition::Finished(Box::new(observed.clone())),
        ));
        c.owner.reports.borrow_mut().insert(2, observed);
        let mut w = c.open();
        let attempt = w.find("intent-1").unwrap();
        let handoff = c.push(&mut w, link(2));
        let position = handoff.sequence();
        c.push(
            &mut w,
            Update::Report(Report {
                operation: "post".into(),
                attempt,
                link: handoff,
            }),
        );
        drop(w);
        let cold = c.cold();
        let Event::Reported(report, finding) = cold.history().last().unwrap().event() else {
            panic!("missing confirmed report");
        };
        assert_eq!(report.attempt.sequence(), intent.sequence());
        assert_eq!(report.link.sequence(), position);
        match (kind, finding) {
            ("produced", Finding::Produced(artifact)) => {
                assert_eq!(artifact.id, "sheet");
                assert_eq!(artifact.version, "v4");
            }
            ("failed", Finding::Failed(Failure::Execution)) => {}
            (
                "cancel",
                Finding::Stopped {
                    cancel: record,
                    dispatched: true,
                },
            ) => {
                assert_eq!(Some(record.sequence()), cancel);
            }
            _ => panic!("cold report does not match {kind}"),
        }
    }
}
