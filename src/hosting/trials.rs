//! Per-check test checkpoints only. Nothing is selected by program arguments
//! or the caller's environment. Each test owns its own synchronization.
use super::*;
use std::{cell::RefCell, fs, path::PathBuf, sync::mpsc, thread, time::Instant};
pub(super) enum Event {
    Publishing,
    Birth(usize),
    MemberHandle(usize, u32, u32),
    Terminal(usize, Termination),
    AfterExec,
    MemberWaitLost(usize),
    LauncherZero,
    FinalPermit(Instant),
    WaitFault,
    WaitLost,
    DelayExit,
    FirstHandle,
    Subscribe,
    HoldLauncher,
    LauncherExit,
    Drained,
    FailPin(PathBuf),
    BeforeCopy,
    PinnedInit(u32, u32),
    Executing(u32, Instant),
    BeforeReplace,
    RejectReplace,
    Replaced,
    TimeoutLocked,
    Remove(PathBuf),
}
// Reopening is a synchronous operation on the caller's thread. It
// must not consume or emit events on the worker's checkpoint stream.
type Reopen = Box<dyn FnMut(&std::path::Path) -> bool>;
thread_local! {static REOPEN:RefCell<Option<Reopen>>=const{RefCell::new(None)};}
pub(super) fn on_reopen(hook: Option<Reopen>) {
    REOPEN.set(hook)
}
pub(super) fn fail_reopen(path: &std::path::Path) -> bool {
    REOPEN.with_borrow_mut(|hook| hook.as_mut().is_some_and(|f| f(path)))
}
type Hook = Box<dyn FnMut(Event) -> bool + Send>;
thread_local! {static ONCE:RefCell<Option<Hook>>=const{RefCell::new(None)};}
pub(super) fn install(hook: Option<Hook>) {
    ONCE.set(hook)
}
pub(super) fn take() -> Option<Hook> {
    ONCE.take()
}
pub(super) fn checkpoint(event: Event) -> bool {
    ONCE.with_borrow_mut(|hook| hook.as_mut().is_some_and(|f| f(event)))
}
fn start(args: &[&str], limit: Duration, hook: Hook) -> (tempfile::TempDir, Workspace, Check) {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("task"), "A").unwrap();
    let mut w = Workspace::open(
        root.path(),
        vec![Grant {
            path: "task".into(),
            writable: false,
        }],
        Command {
            argv: args.iter().copied().map(String::from).collect(),
            timeout: limit,
        },
    )
    .unwrap();
    install(Some(hook));
    let check = w
        .start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
        .unwrap();
    (root, w, check)
}
const LIMIT: Duration = Duration::from_secs(7);
fn child(pid: u32) -> u32 {
    fs::read_to_string(format!("/proc/{pid}/task/{pid}/children"))
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}
fn no_live_process(pids: &[u32]) {
    for pid in pids {
        match fs::read_to_string(format!("/proc/{pid}/status")) {
            Ok(s) => assert!(s.contains("State:\tZ")),
            Err(err) => assert_eq!(err.kind(), std::io::ErrorKind::NotFound),
        }
    }
}
#[tokio::test]
async fn failed_gate_recheck_never_opens_gate_or_releases_live_setup() {
    let (tx, rx) = mpsc::channel();
    let (_root, mut w, c) = start(
        &["/usr/bin/sleep", "12"],
        LIMIT,
        Box::new(move |stage| {
            if let Event::PinnedInit(launcher, init) = stage {
                tx.send([launcher, init, child(init)]).unwrap();
                return true;
            }
            false
        }),
    );
    let tree = rx.recv_timeout(LIMIT).unwrap();
    assert_eq!(w.finish_check(&c).await, Err(Error::Isolation));
    assert!(w.pending_check().is_none());
    no_live_process(&tree);
}
#[tokio::test]
async fn real_gate_activation_competes_with_cancellation() {
    let (tx, rx) = mpsc::channel();
    let (release, blocked) = mpsc::channel();
    let (_root, mut w, c) = start(
        &["/usr/bin/sleep", "12"],
        LIMIT,
        Box::new(move |stage| {
            if let Event::PinnedInit(launcher, init) = stage {
                tx.send([launcher, init, child(init)]).unwrap();
                blocked.recv_timeout(LIMIT).unwrap();
            }
            false
        }),
    );
    let tree = rx.recv_timeout(LIMIT).unwrap();
    c.cancel();
    release.send(()).unwrap();
    assert_eq!(w.finish_check(&c).await, Err(Error::Cancelled));
    assert!(w.pending_check().is_none());
    no_live_process(&tree);
}
#[tokio::test]
async fn real_simultaneous_stop_and_timeout_and_late_stop_keep_first_reason() {
    for simultaneous in [true, false] {
        let (tx, rx) = mpsc::channel();
        let (release, blocked) = mpsc::channel();
        let mut seen = false;
        let (_root, mut w, c) = start(
            &[
                "/usr/bin/python3",
                "-I",
                "-B",
                "-c",
                "import signal,time; signal.signal(signal.SIGTERM,signal.SIG_IGN); time.sleep(12)",
            ],
            Duration::from_millis(750),
            Box::new(move |stage| {
                if matches!(stage, Event::Executing(..)) {
                    if seen {
                        return false;
                    }
                    seen = true;
                }
                let pause = matches!(stage, Event::Executing(..) | Event::TimeoutLocked);
                if pause || matches!(stage, Event::PinnedInit(..)) {
                    tx.send(stage).unwrap();
                }
                if pause {
                    blocked.recv_timeout(LIMIT).unwrap();
                }
                false
            }),
        );
        assert!(matches!(rx.recv_timeout(LIMIT), Ok(Event::PinnedInit(..))));
        let Event::Executing(launcher, deadline) = rx.recv_timeout(LIMIT).unwrap() else {
            panic!("target not witnessed")
        };
        let init = child(launcher);
        let task = child(init);
        assert_eq!(
            fs::canonicalize(format!("/proc/{task}/exe")).unwrap(),
            fs::canonicalize("/usr/bin/python3").unwrap()
        );
        let args = fs::read(format!("/proc/{launcher}/cmdline")).unwrap();
        let fields: Vec<_> = args.split(|b| *b == 0).collect();
        let copy = fields.windows(2).find(|p| p[1] == b"/work").unwrap()[0];
        let copy = PathBuf::from(std::str::from_utf8(copy).unwrap());
        assert!(copy.join("task").is_file());
        assert!(Instant::now() < deadline);
        thread::sleep(
            deadline.saturating_duration_since(Instant::now()) + Duration::from_millis(20),
        );
        if simultaneous {
            c.cancel()
        }
        release.send(()).unwrap();
        if !simultaneous {
            assert!(matches!(rx.recv_timeout(LIMIT), Ok(Event::TimeoutLocked)));
            let status = fs::read_to_string(format!("/proc/{task}/status")).unwrap();
            let ignored = status
                .lines()
                .find_map(|s| s.strip_prefix("SigIgn:"))
                .unwrap();
            assert_ne!(
                u64::from_str_radix(ignored.trim(), 16).unwrap() & (1 << 14),
                0
            );
            c.cancel();
            release.send(()).unwrap();
        }
        let Effect::Checked { status, .. } = tokio::time::timeout(LIMIT, w.finish_check(&c))
            .await
            .unwrap()
            .unwrap()
        else {
            panic!()
        };
        println!("simultaneous={simultaneous}, original check settled as {status:?}");
        assert_eq!(
            status,
            if simultaneous {
                Status::Cancelled
            } else {
                Status::Timeout
            }
        );
        assert!(!copy.exists());
        no_live_process(&[launcher, init, task]);
        assert_eq!(w.finish_check(&c).await, Err(Error::Conflict));
    }
}

#[tokio::test]
async fn late_first_successful_remove_never_restores_passed() {
    for waiting in [true, false] {
        let (tx, rx) = mpsc::channel();
        let (release, blocked) = mpsc::channel();
        let (_root, mut w, c) = start(
            &["/usr/bin/true"],
            LIMIT,
            Box::new(move |stage| {
                if let Event::Remove(path) = stage {
                    tx.send(path).unwrap();
                    blocked.recv_timeout(LIMIT).unwrap();
                }
                false
            }),
        );
        let copy = rx.recv_timeout(LIMIT).unwrap();
        let start = Instant::now();
        if waiting {
            assert_eq!(
                tokio::time::timeout(Duration::from_secs(3), w.finish_check(&c))
                    .await
                    .unwrap(),
                Err(Error::Unknown)
            );
            assert!(start.elapsed() >= Duration::from_millis(1800));
        } else {
            thread::sleep(Duration::from_millis(2100));
        }
        assert!(copy.join("task").is_file());
        assert!(matches!(
            w.start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new()),
            Err(Error::Busy)
        ));
        if waiting {
            assert_eq!(w.finish_check(&c).await, Err(Error::Unknown));
            assert!(w.pending_check().is_some());
        }
        release.send(()).unwrap();
        // A caller can also arrive only after the delayed deletion has completed.
        while copy.exists() {
            assert!(start.elapsed() < LIMIT);
            thread::sleep(Duration::from_millis(5))
        }
        while w.pending_check().is_some() {
            assert!(start.elapsed() < LIMIT);
            assert_eq!(w.finish_check(&c).await, Err(Error::Unknown));
            thread::sleep(Duration::from_millis(5));
        }
        assert!(rx.try_recv().is_err());
        assert_eq!(w.finish_check(&c).await, Err(Error::Conflict));
        println!(
            "waiting={waiting}, delayed removal {:?}, result remained Unknown",
            start.elapsed()
        );
    }
}

// Inject exactly one failed observation of a chosen directory on the test thread.
type StatFault = ((u64, u64), usize);
thread_local! {static STAT:std::cell::Cell<Option<StatFault>>=const{std::cell::Cell::new(None)};}
pub(super) fn stat_fault(point: Option<StatFault>) -> Option<StatFault> {
    STAT.replace(point)
}
pub(super) fn fail_directory_stat(object: (u64, u64)) -> bool {
    let Some((wanted, remaining)) = STAT.get() else {
        return false;
    };
    if object != wanted {
        return false;
    }
    STAT.set(remaining.checked_sub(1).map(|n| (wanted, n)));
    remaining == 0
}

#[tokio::test]
async fn broken_supervision_before_or_after_eof_survives_graceful_zero_exit() {
    for after_eof in [false, true] {
        let mut once = false;
        let (_root, mut w, c) = start(
            &[
                "/usr/bin/python3",
                "-I",
                "-B",
                "-c",
                "import os,signal,time; signal.signal(signal.SIGTERM,lambda *_:exit(0)); os.close(1); os.close(2); time.sleep(0.5)",
            ],
            LIMIT,
            Box::new(move |event| {
                if !after_eof && matches!(event, Event::Executing(..)) && !once {
                    thread::sleep(Duration::from_millis(200));
                }
                if after_eof && matches!(event, Event::DelayExit) {
                    return !once;
                }
                let trigger = matches!(
                    (after_eof, event),
                    (true, Event::Drained) | (false, Event::WaitFault)
                );
                trigger && !std::mem::replace(&mut once, true)
            }),
        );
        let receipt = w.finish_check_receipt(&c).await.unwrap();
        assert_eq!(
            receipt.program(),
            Program::Started(Some(Termination::Exit(0)))
        );
        assert_eq!(receipt.outcome(), CheckOutcome::Unknown);
        assert!(receipt.stdout_drained() && receipt.stderr_drained());
        assert_eq!(receipt.stop_reason(), None);
        assert_eq!(receipt.cleanup(), Cleanup::OnTime);
    }
}

#[tokio::test]
async fn original_owner_reaps_after_deadline_without_a_second_stop() {
    let (tx, rx) = mpsc::channel();
    let (_root, mut w, c) = start(
        &["/usr/bin/sleep", "10"],
        Duration::from_millis(600),
        Box::new(move |event| {
            match event {
                Event::TimeoutLocked => thread::sleep(Duration::from_millis(2100)),
                Event::Remove(path) => tx.send(path).unwrap(),
                _ => (),
            }
            false
        }),
    );
    assert!(matches!(
        w.finish_check_receipt(&c).await,
        Err(Error::Unknown)
    ));
    assert!(w.pending_check().is_some());
    let copy = rx.recv_timeout(LIMIT).unwrap();
    let receipt = late(&mut w, &c).await;
    assert!(!copy.exists());
    assert_eq!(receipt.outcome(), CheckOutcome::Unknown);
    assert_eq!(receipt.cleanup(), Cleanup::Late);
    assert_eq!(receipt.stop_reason(), Some(CheckStop::Timeout));
    assert!(matches!(
        receipt.program(),
        Program::Started(Some(Termination::Signal(_)))
    ));
}

#[tokio::test]
async fn stop_does_not_hide_a_subsequent_wait_fault() {
    let mut stopped = false;
    let (_root, mut w, c) = start(
        &["/usr/bin/sleep", "8"],
        Duration::from_millis(600),
        Box::new(move |event| match event {
            Event::TimeoutLocked => {
                stopped = true;
                false
            }
            Event::WaitFault => std::mem::take(&mut stopped),
            _ => false,
        }),
    );
    let receipt = w.finish_check_receipt(&c).await.unwrap();
    assert_eq!(receipt.outcome(), CheckOutcome::Unknown);
    assert_eq!(receipt.stop_reason(), Some(CheckStop::Timeout));
    assert_eq!(receipt.cleanup(), Cleanup::OnTime);
    assert_eq!(
        receipt.program(),
        Program::Started(Some(Termination::Signal(15)))
    );
}

#[tokio::test]
async fn observed_setup_failure_wins_over_simultaneous_cancellation() {
    let (tx, rx) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let (_root, mut w, c) = start(
        &["/usr/bin/true"],
        LIMIT,
        Box::new(move |event| {
            if matches!(event, Event::PinnedInit(..)) {
                tx.send(()).unwrap();
                gate.recv_timeout(LIMIT).unwrap();
                return true;
            }
            false
        }),
    );
    rx.recv_timeout(LIMIT).unwrap();
    c.cancel();
    release.send(()).unwrap();
    let receipt = w.finish_check_receipt(&c).await.unwrap();
    assert_eq!(
        receipt.outcome(),
        CheckOutcome::Unavailable(Setup::Isolation)
    );
    assert_eq!(receipt.stop_reason(), None);
    assert_eq!(receipt.program(), Program::NotAttempted);
}

async fn late(w: &mut Workspace, c: &Check) -> CheckReceipt {
    let until = Instant::now() + LIMIT;
    loop {
        assert!(Instant::now() < until);
        match w.finish_check_receipt(c).await {
            Err(Error::Unknown) if w.pending_check().is_some() => {
                thread::sleep(Duration::from_millis(10))
            }
            r => return r.unwrap(),
        }
    }
}

#[tokio::test]
async fn initial_refusal_starts_deadline_and_releases_copy_before_wait() {
    let (tx, rx) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let (_root, mut w, c) = start(
        &["/usr/bin/true"],
        LIMIT,
        Box::new(move |event| match event {
            Event::FirstHandle => true,
            Event::HoldLauncher => matches!(gate.try_recv(), Err(mpsc::TryRecvError::Empty)),
            Event::Remove(path) => {
                tx.send(path).unwrap();
                false
            }
            _ => false,
        }),
    );
    assert!(matches!(
        tokio::time::timeout(Duration::from_secs(3), w.finish_check_receipt(&c)).await,
        Ok(Err(Error::Unknown))
    ));
    assert!(w.pending_check().is_some());
    let path = rx.recv_timeout(LIMIT).unwrap();
    let until = Instant::now() + LIMIT;
    while path.exists() {
        assert!(Instant::now() < until);
        thread::sleep(Duration::from_millis(5));
    }
    release.send(()).unwrap();
    let r = late(&mut w, &c).await;
    assert_eq!(r.program(), Program::NotAttempted);
    assert!(r.stdout_drained() && r.stderr_drained());
    assert_eq!(r.cleanup(), Cleanup::Late);
    assert_eq!(r.outcome(), CheckOutcome::Unknown);
}

#[tokio::test]
async fn delayed_tree_reaps_while_standalone_removal_keeps_failing() {
    let (tx, rx) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let mut pid = None;
    let (_root, mut w, c) = start(
        &["/usr/bin/sleep", "8"],
        Duration::from_millis(600),
        Box::new(move |event| {
            match event {
                Event::Executing(id, _) => pid = Some(id),
                Event::TimeoutLocked => thread::sleep(Duration::from_millis(2100)),
                Event::Remove(path)
                    if matches!(gate.try_recv(), Err(mpsc::TryRecvError::Empty)) =>
                {
                    tx.send((pid.unwrap(), path)).unwrap();
                    return true;
                }
                _ => (),
            }
            false
        }),
    );
    let (launcher, copy) = rx.recv_timeout(LIMIT).unwrap();
    for _ in 0..8 {
        rx.recv_timeout(LIMIT).unwrap();
    }
    let result = fs::metadata(format!("/proc/{launcher}"))
        .err()
        .map(|e| e.kind());
    assert!(copy.join("task").is_file());
    assert!(w.pending_check().is_some());
    release.send(()).unwrap();
    let r = late(&mut w, &c).await;
    assert_eq!(result, Some(std::io::ErrorKind::NotFound));
    assert!(!copy.exists());
    assert_eq!(r.stop_reason(), Some(CheckStop::Timeout));
    assert_eq!(r.outcome(), CheckOutcome::Unknown);
    assert_eq!(r.cleanup(), Cleanup::Late);
}

#[tokio::test]
async fn consumed_wait_status_without_proof_keeps_the_slot() {
    let (_root, mut w, c) = start(
        &["/usr/bin/true"],
        LIMIT,
        Box::new(|event| matches!(event, Event::WaitLost)),
    );
    assert!(matches!(
        w.finish_check_receipt(&c).await,
        Err(Error::Unknown)
    ));
    assert!(w.pending_check().is_some());
    assert_eq!(w.finish_check(&c).await, Err(Error::Unknown));
    assert!(w.pending_check().is_some());
}

#[tokio::test]
async fn completed_initial_refusal_is_not_a_command_failure() {
    for subscribe in [false, true] {
        let (_root, mut w, c) = start(
            &["/usr/bin/true"],
            LIMIT,
            Box::new(move |event| {
                matches!(
                    (subscribe, event),
                    (true, Event::Subscribe) | (false, Event::FirstHandle)
                )
            }),
        );
        let r = w.finish_check_receipt(&c).await.unwrap();
        assert_eq!(r.outcome(), CheckOutcome::Unavailable(Setup::Isolation));
        assert_eq!(r.program(), Program::NotAttempted);
        assert_eq!(r.stop_reason(), None);
        assert!(r.stdout_drained() && r.stderr_drained());
        assert_eq!(r.cleanup(), Cleanup::OnTime);
        assert!(w.pending_check().is_none());
    }
}

#[tokio::test]
async fn missing_member_handle_requires_release_proof_before_collection() {
    for index in [1, 2] {
        for lose_wait in [false, true] {
            let (tx, rx) = mpsc::channel();
            let (_root, mut w, c) = start(
                &["/usr/bin/true"],
                LIMIT,
                Box::new(move |event| {
                    let missing = matches!(event, Event::MemberHandle(i, ..) if i == index);
                    if let Event::MemberWaitLost(i) = event {
                        return lose_wait && i == index;
                    }
                    tx.send(event).unwrap();
                    missing
                }),
            );
            let result = w.finish_check_receipt(&c).await;
            assert_member_cleanup(rx, index, lose_wait);
            if lose_wait {
                assert!(matches!(result, Err(Error::Unknown)));
                assert!(w.pending_check().is_some());
                assert_eq!(w.finish_check(&c).await, Err(Error::Unknown));
            } else {
                let r = result.unwrap();
                assert_eq!(r.program(), Program::NotAttempted);
                assert_eq!(r.outcome(), CheckOutcome::Unavailable(Setup::Isolation));
                assert!(r.stdout_drained() && r.stderr_drained());
                assert_eq!(r.cleanup(), Cleanup::OnTime);
                assert!(w.pending_check().is_none());
            }
        }
    }
}

fn assert_member_cleanup(events: mpsc::Receiver<Event>, index: usize, lose_wait: bool) {
    let mut pids = Vec::new();
    let mut terminals = Vec::new();
    let mut removed = None;
    for event in events.try_iter() {
        match event {
            Event::MemberHandle(i, parent, child) => {
                if i == 1 {
                    pids.push(parent);
                }
                pids.push(child);
            }
            Event::Terminal(i, _) => terminals.push(i),
            Event::Remove(path) => removed = Some(path),
            Event::PinnedInit(..) | Event::Executing(..) | Event::FinalPermit(_) => {
                panic!("unverified member was admitted")
            }
            _ => (),
        }
    }
    assert!(pids.len() > index);
    let expected: Vec<_> = (0..pids.len())
        .filter(|i| !lose_wait || *i != index)
        .collect();
    terminals.sort_unstable();
    assert_eq!(terminals, expected);
    assert!(!removed.unwrap().exists());
    no_live_process(&pids);
}
