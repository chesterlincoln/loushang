//! Per-check test checkpoints only. Nothing is selected by program arguments
//! or the caller's environment. Each test owns its own synchronization.
use super::*;
use std::{cell::RefCell, fs, path::PathBuf, sync::mpsc, thread, time::Instant};
pub(super) enum Event {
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
fn no_live_process(pids: [u32; 3]) {
    for pid in pids {
        match fs::read_to_string(format!("/proc/{pid}/status")) {
            Ok(s) => assert!(s.contains("State:\tZ")),
            Err(err) => assert_eq!(err.kind(), std::io::ErrorKind::NotFound),
        }
    }
}
#[tokio::test]
async fn failed_second_pin_never_opens_gate_or_releases_live_setup() {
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
    no_live_process(tree);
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
    no_live_process(tree);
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
                tx.send(stage).unwrap();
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
        no_live_process([launcher, init, task]);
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
