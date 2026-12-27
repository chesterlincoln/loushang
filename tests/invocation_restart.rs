//! 父进程持有受信目录。写者进程结束后只查证和重开，不交付发送权限。
//! 同一临时盘上分开保存独立回执，仅模拟进程失联，不保证掉电或抗回滚。
#[path = "invocation_errors/search.rs"]
mod search;
#[path = "invocation_restart/writer.rs"]
mod writer;

use loushang::{
    ai::{self, Stop, Transport},
    harness::model_input::{
        Projection,
        archive::Checkpoint,
        journal::{self, Error, History, Journal, Revision},
    },
};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    os::unix::{
        fs::{DirBuilderExt, MetadataExt, PermissionsExt},
        process::ExitStatusExt,
    },
    path::Path,
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
    time::timeout,
};

const CHILD: &str = "LOUSHANG_HR25_WRITER";
const WAIT: Duration = Duration::from_secs(15);
const SOURCE: [u8; 32] = [51; 32];
const SITE: [u8; 32] = [99; 32];
const PREPARED: &str = "prepared";
const SEALED: &str = "sealed";
const SAVED: &str = "saved";

fn roots(root: &Path) -> [File; 2] {
    ["data", "control"].map(|name| File::open(root.join(name)).unwrap())
}

fn origin(root: &Path) -> Value {
    let ids = roots(root).map(|dir| {
        let meta = dir.metadata().unwrap();
        [meta.dev(), meta.ino()]
    });
    json!([
        "travel",
        "tickets",
        "search",
        "lookup",
        SOURCE,
        search::ASSEMBLY.mount.generation,
        ids
    ])
}

fn intent(site: [u8; 32], before: Checkpoint, input: &Projection) -> Value {
    json!([
        site,
        before.count,
        before.seal,
        input.call_id(),
        input.attempt(),
        input.logical_digest(),
        input.prepared_digest()
    ])
}

fn usage() -> ai::Usage {
    ai::Usage {
        input: Some(31),
        output: Some(2),
        cache_read: Some(0),
        ..Default::default()
    }
}

fn receipt<T: serde::de::DeserializeOwned>(root: &Path, name: &str) -> T {
    let file = File::open(root.join("custody").join(name)).unwrap();
    serde_json::from_reader(file).unwrap()
}

fn revision(root: &Path, name: &str) -> Revision {
    let (number, seal, count, prepared) = receipt(root, name);
    Revision {
        number,
        seal,
        prepared: Checkpoint {
            count,
            seal: prepared,
        },
    }
}

fn check_attempts(root: &Path, first: Checkpoint, history: &History) -> [Checkpoint; 3] {
    let log = history.preparations();
    let mut before = first;
    let mut call = None;
    let positions = [1_u16, 2, 3].map(|number| {
        let (count, seal) = receipt(root, &format!("confirm-{number}"));
        let at = Checkpoint { count, seal };
        assert_eq!(count, u32::from(number));
        assert_eq!(log.position(count), Some(at));
        let snapshot = log.read(at).unwrap();
        let input = snapshot.input();
        assert_eq!(snapshot.site(), SITE);
        assert_eq!(input.attempt(), number);
        let id = call.get_or_insert_with(|| input.call_id().to_owned());
        assert_eq!(input.call_id(), id.as_str());
        let saved: Value = receipt(root, &format!("intent-{number}"));
        assert_eq!(saved, intent(snapshot.site(), before, input));
        before = at;
        at
    });
    assert_eq!(log.observed(), before);
    assert_eq!(history.observed().prepared, before);
    positions
}

fn check_outcomes(history: &History, positions: &[Checkpoint], sealed: bool) {
    let tip = history.observed();
    assert_eq!(tip.number, 3 + u32::from(sealed));
    for &at in positions {
        let result = history.outcome(at).unwrap();
        if !sealed {
            assert!(result.is_none());
            continue;
        }
        let terminal = result.unwrap();
        assert!(terminal.revision() == tip);
        assert_eq!(terminal.preparations(), positions);
        assert_eq!(
            terminal.attempts(),
            [
                Transport::HttpStatus(503),
                Transport::HttpStatus(502),
                Transport::Response,
            ]
        );
        let outcome = terminal.outcome();
        let snapshot = history.preparations().read(at).unwrap();
        assert_eq!(outcome.call_id, snapshot.input().call_id());
        assert_eq!(outcome.attempts, 3);
        assert_eq!(outcome.result, Ok(Stop::Complete));
        assert_eq!(outcome.usage, &usage());
    }
}

// 本夹具只有一项工作和一代控制权，已核对原始根后仍只采信独立末修订。
fn handoff(root: &Path, data: &File, control: &File) -> Option<Journal> {
    if !root.join("custody/tip").try_exists().unwrap() {
        return None;
    }
    let tip = revision(root, "tip");
    Some(Journal::resume_tracked(SOURCE, tip, data, control).unwrap())
}

fn verify(root: &Path, window: &str) {
    assert_eq!(receipt::<Value>(root, "origin"), origin(root));
    let [data, control] = roots(root);
    let floor = revision(root, "floor");
    assert_eq!((floor.number, floor.prepared.count), (0, 0));
    let read = || journal::inspect_tracked(SOURCE, floor, &data, &control).unwrap();
    let history = read();
    let positions = check_attempts(root, floor.prepared, &history);
    check_outcomes(&history, &positions, window != PREPARED);
    // 旧修订只能作读下界。末修订未独立保存时，禁止用 observed 替代。
    assert_eq!(
        Journal::resume_tracked(SOURCE, floor, &data, &control).err(),
        Some(Error::Diverged)
    );
    let saved = root.join("custody/tip");
    assert_eq!(saved.try_exists().unwrap(), window == SAVED);
    if window == SAVED {
        // 另验成功保管后回执失联。保留原件，找回之前只能查证。
        let withheld = root.join("withheld");
        fs::rename(&saved, &withheld).unwrap();
        assert!(handoff(root, &data, &control).is_none());
        assert!(read().observed() == history.observed());
        fs::rename(withheld, &saved).unwrap();
        assert!(revision(root, "tip") == history.observed());
        let writer = handoff(root, &data, &control).unwrap();
        assert!(writer.revision() == Some(history.observed()));
        assert_eq!(writer.confirmed(), positions[2]);
        drop(writer);
    } else {
        assert!(handoff(root, &data, &control).is_none());
    }
    let again = read();
    assert!(again.observed() == history.observed());
    check_outcomes(&again, &positions, window != PREPARED);
    assert_eq!(saved.try_exists().unwrap(), window == SAVED);
    assert_eq!(receipt::<usize>(root, "sends"), 3);
}

async fn supervise(root: &Path, window: &str) {
    let marker = uuid::Uuid::new_v4().to_string();
    fs::write(root.join(&marker), window).unwrap();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "cold_recovery", "--nocapture"])
        .current_dir(root)
        .env_clear()
        .env(CHILD, marker)
        .env("TMPDIR", std::env::temp_dir())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap()).lines();
    let ready = format!("HR25 {window}");
    loop {
        let line = output.next_line().await.unwrap().expect("写者未到指定停点");
        if line == ready {
            break;
        }
    }
    if window == SAVED {
        assert!(child.wait().await.unwrap().success());
        return;
    }
    let [data, control] = roots(root);
    let floor = revision(root, "floor");
    assert_eq!(
        journal::inspect_tracked(SOURCE, floor, &data, &control).err(),
        Some(Error::Busy)
    );
    child.start_kill().unwrap();
    let status = child.wait().await.unwrap();
    assert_eq!(status.signal(), Some(9));
}

#[test]
fn cold_recovery() {
    if let Ok(marker) = std::env::var(CHILD) {
        let marker = uuid::Uuid::parse_str(&marker).unwrap();
        assert_eq!(
            std::env::current_dir().unwrap().parent().unwrap(),
            std::env::temp_dir().canonicalize().unwrap()
        );
        let window = fs::read_to_string(marker.to_string()).unwrap();
        return writer::run(&window);
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    for window in [PREPARED, SEALED, SAVED] {
        let dir = tempfile::Builder::new()
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir()
            .unwrap();
        let root = dir.path();
        for name in ["data", "control", "session", "custody"] {
            fs::DirBuilder::new()
                .mode(0o700)
                .create(root.join(name))
                .unwrap();
        }
        runtime.block_on(async {
            timeout(WAIT, supervise(root, window))
                .await
                .expect("写者握手或退出超时");
        });
        verify(root, window);
        dir.close().unwrap();
    }
}
