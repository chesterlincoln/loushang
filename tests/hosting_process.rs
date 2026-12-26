//! Independent Linux observations. No production launcher or private job handle access.
use loushang::hosting::*;
use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};
use tokio::time::timeout;

const WATCH: Duration = Duration::from_secs(4);
fn open(root: &Path, mark: &str, mode: &str, limit: Duration) -> Workspace {
    Workspace::open(
        root,
        vec![Grant {
            path: "check.py".into(),
            writable: false,
        }],
        Command {
            argv: vec![
                "/usr/bin/python3".into(),
                "-I".into(),
                "-B".into(),
                "check.py".into(),
                mark.into(),
                mode.into(),
            ],
            timeout: limit,
        },
    )
    .unwrap()
}
fn fixture(mode: &str, limit: Duration) -> (tempfile::TempDir, String, Workspace) {
    let dir = tempfile::tempdir().unwrap();
    let mark = format!("ls{}", &uuid::Uuid::new_v4().simple().to_string()[..11]);
    // The detached child has no output pipes. Its comm changes only after
    // stdin EOF, the two large writes and the parent's signal setup.
    fs::write(
        dir.path().join("check.py"),
        r#"
import os, signal, sys, time
mark, mode = sys.argv[1:]
assert not sys.stdin.read()
signal.signal(signal.SIGTERM, (lambda *_: sys.exit(0)) if mode == "grace" else signal.SIG_IGN)
for _ in range(64):
    os.write(1,b"A"*8192)
    os.write(2,b"B"*8192)
os.close(1)
os.close(2)
if os.fork()==0:
    os.setsid()
    with open("/proc/self/comm","w") as f: f.write(mark)
    time.sleep(15)
    os._exit(1)
time.sleep(.75 if mode=="normal" else 12)
"#,
    )
    .unwrap();
    let w = open(dir.path(), &mark, mode, limit);
    (dir, mark, w)
}

fn children(pid: u32) -> Vec<u32> {
    let mut ids = vec![];
    if let Ok(tasks) = fs::read_dir(format!("/proc/{pid}/task")) {
        for task in tasks.flatten() {
            if let Ok(list) = fs::read_to_string(task.path().join("children")) {
                ids.extend(
                    list.split_whitespace()
                        .filter_map(|s| s.parse::<u32>().ok()),
                );
            }
        }
    }
    ids
}

struct Observation {
    processes: [u32; 4],
    copy: PathBuf,
}
fn observe(marker: &str) -> Observation {
    let start = Instant::now();
    loop {
        for launcher in children(std::process::id()) {
            let Ok(args) = fs::read(format!("/proc/{launcher}/cmdline")) else {
                continue;
            };
            let fields: Vec<_> = args.split(|c| *c == 0).collect();
            if !fields.contains(&marker.as_bytes()) {
                continue;
            }
            let Some(copy) = fields
                .windows(2)
                .find(|p| p[1] == b"/work")
                .map(|p| PathBuf::from(String::from_utf8(p[0].to_vec()).unwrap()))
            else {
                continue;
            };
            for init in children(launcher) {
                for command in children(init) {
                    for descendant in children(command) {
                        if fs::read_to_string(format!("/proc/{descendant}/comm"))
                            .unwrap_or_default()
                            .trim()
                            == marker
                        {
                            assert!(copy.join("check.py").exists());
                            return Observation {
                                processes: [launcher, init, command, descendant],
                                copy,
                            };
                        }
                    }
                }
            }
        }
        assert!(start.elapsed() < WATCH, "missing real descendant");
        thread::sleep(Duration::from_millis(5));
    }
}

fn settled(record: &Observation) -> bool {
    !record.copy.exists()
        && !Path::new(&format!("/proc/{}", record.processes[0])).exists()
        && record.processes.iter().all(|pid| {
            match fs::read_to_string(format!("/proc/{pid}/status")) {
                Ok(s) => s.contains("State:\tZ"),
                Err(err) => err.kind() == std::io::ErrorKind::NotFound,
            }
        })
}

fn verify(result: Effect, expected: Status) {
    let Effect::Checked {
        status,
        stdout,
        stderr,
        stdout_truncated,
        stderr_truncated,
    } = result
    else {
        panic!("expected check")
    };
    assert_eq!(status, expected);
    assert_eq!(stdout, "A".repeat(65536));
    assert_eq!(stderr, "B".repeat(65536));
    assert!(stdout_truncated && stderr_truncated);
}

#[test]
fn survives_caller_runtime_and_cannot_move_to_reopened_workspace() {
    let (dir, mark, mut w) = fixture("normal", WATCH);
    let signal = Cancellation::new();
    let runtime = || {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap()
    };
    let plan = w.plan(Operation::Check).unwrap();
    drop(w.execute(plan, &signal)); // never polled
    assert!(w.pending_check().is_none());
    runtime().block_on(async {
        let p = w.plan(Operation::Check).unwrap();
        assert!(
            timeout(Duration::from_millis(40), w.execute(p, &signal))
                .await
                .is_err()
        );
    });
    let record = observe(&mark);
    let mut other = open(dir.path(), &mark, "normal", WATCH);
    let handle = w.pending_check().unwrap();
    runtime().block_on(async {
        assert_eq!(other.finish_check(&handle).await, Err(Error::Conflict));
        for _ in 0..2 {
            assert!(
                timeout(Duration::from_millis(25), w.finish_check(&handle))
                    .await
                    .is_err()
            );
            assert_eq!(record.processes, observe(&mark).processes);
        }
        verify(
            timeout(WATCH, w.finish_check(&handle))
                .await
                .unwrap()
                .unwrap(),
            Status::Passed,
        );
    });
    assert!(settled(&record));
}

#[tokio::test]
async fn reaps_detached_descendants_after_stop_and_after_deadline() {
    for mode in ["grace", "ignore", "deadline"] {
        let limit = if mode == "deadline" {
            Duration::from_millis(950)
        } else {
            WATCH
        };
        let (_dir, mark, mut w) = fixture(mode, limit);
        let handle = w
            .start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
            .unwrap();
        let record = observe(&mark);
        let start = Instant::now();
        let expected = if mode == "deadline" {
            Status::Timeout
        } else {
            handle.cancel();
            Status::Cancelled
        };
        verify(
            timeout(WATCH, w.finish_check(&handle))
                .await
                .unwrap()
                .unwrap(),
            expected,
        );
        assert!(settled(&record));
        println!(
            "mode={mode} tree and scratch settled after observation in {:?}",
            start.elapsed()
        );
    }
}

#[test]
fn workspace_drop_requests_cleanup_even_without_a_runtime() {
    let (_dir, mark, mut w) = fixture("ignore", WATCH);
    let signal = Cancellation::new();
    let _handle = w
        .start_check(w.plan(Operation::Check).unwrap(), &signal)
        .unwrap();
    let record = observe(&mark);
    drop(w);
    let start = Instant::now();
    while !settled(&record) {
        assert!(start.elapsed() < Duration::from_secs(3));
        thread::sleep(Duration::from_millis(5));
    }
    assert!(!signal.is_cancelled());
}

#[tokio::test]
async fn non_launch_and_genuine_exit_127_are_distinct() {
    for (args, expected) in [
        (vec!["/usr/bin/ls-host01-missing"], Some(Error::Isolation)),
        (vec!["/usr/bin/sh", "-c", "exit 127"], Some(Error::Unknown)),
        (
            vec![
                "/usr/bin/python3",
                "-I",
                "-B",
                "-c",
                "import sys,time; time.sleep(.25); sys.exit(127)",
            ],
            None,
        ),
    ] {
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
                timeout: WATCH,
            },
        )
        .unwrap();
        let c = w
            .start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
            .unwrap();
        let result = timeout(WATCH, w.finish_check(&c)).await.unwrap();
        println!("{:?} -> {result:?}", args[0]);
        if let Some(e) = expected {
            assert_eq!(result, Err(e))
        } else {
            assert!(matches!(
                result,
                Ok(Effect::Checked {
                    status: Status::Failed,
                    ..
                })
            ))
        }
        assert!(w.pending_check().is_none());
        assert_eq!(w.finish_check(&c).await, Err(Error::Conflict));
    }
}
