//! Exercise real disk growth, cold recovery and interprocess exclusion.
use loushang::{
    ai::*,
    harness::model_input::{
        Projection,
        archive::Archive,
        journal::{self, Journal, inspect},
    },
};
use serde_json::Value;
use std::{
    fs::{self, File, Permissions},
    os::unix::fs::PermissionsExt,
    process::Command,
    time::Instant,
};
use tempfile::TempDir;

fn root() -> TempDir {
    tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}
fn total(roots: &[TempDir; 2]) -> u64 {
    roots
        .iter()
        .flat_map(|d| fs::read_dir(d.path()).unwrap())
        .map(|e| e.unwrap().metadata().unwrap().len())
        .sum()
}
const SOURCE: [u8; 32] = [74; 32];
#[test]
fn preserves_one_shared_large_input_and_real_growth() {
    let catalog = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    let retained = (0..100_000u32)
        .map(|i| format!("sample {i}\n"))
        .collect::<String>();
    assert!(retained.len() > 1024 * 1024);
    let mut c = Context::user(retained.clone());
    let mut body = serde_json::json!([retained]);
    let roots = [root(), root()];
    let [data, control] = roots.each_ref().map(|d| File::open(d.path()).unwrap());
    let mut writer = Journal::create(SOURCE, &data, &control).unwrap();
    let init = total(&roots);
    let mut positions = vec![];
    let mut times = vec![];
    for i in 1..=16u8 {
        let value = format!("measurement {i}");
        c.messages.push(Message::User(value.clone()));
        body.as_array_mut().unwrap().push(Value::String(value));
        for attempt in 1..=if i == 1 { 2 } else { 1 } {
            let p = Projection::capture(
                Request {
                    model,
                    context: &c,
                    generation: &Generation::default(),
                    streaming: false,
                    schema: None,
                },
                Prepared {
                    call_id: &format!("record{i}"),
                    model: model.id(),
                    body: &body,
                    attempt,
                },
            )
            .unwrap();
            let start = Instant::now();
            let at = writer.append([i; 32], &p).unwrap();
            times.push(start.elapsed());
            positions.push((at, p.logical_digest(), p.prepared_digest()));
        }
    }
    let tip = writer.confirmed();
    drop(writer);
    let disk = total(&roots) - init;
    let start = Instant::now();
    let read = inspect(SOURCE, tip, &data, &control).unwrap();
    times.sort();
    eprintln!(
        "17 attempts, disk={disk} bytes, raw source={}, append median={:?} max={:?}, restore={:?}",
        retained.len(),
        times[times.len() / 2],
        times.last().unwrap(),
        start.elapsed()
    );
    assert!(disk < 2 * retained.len() as u64);
    for (at, a, b) in positions.into_iter().rev() {
        let s = read.read(at).unwrap();
        assert_eq!(s.input().logical_digest(), a);
        assert_eq!(s.input().prepared_digest(), b);
    }
}

// The child is read-only and cannot create or modify entries.
fn child_checks_occupied_roots() {
    let Some(base) = std::env::var_os("LOUSHANG_HM04_QUERY_ONLY") else {
        return;
    };
    let marker = std::env::var("LOUSHANG_HM04_FIXTURE").unwrap();
    let uuid = uuid::Uuid::parse_str(&marker).unwrap();
    let dir = std::path::Path::new(&base).canonicalize().unwrap();
    assert_eq!(
        dir.parent().unwrap(),
        std::env::temp_dir().canonicalize().unwrap()
    );
    assert!(
        fs::symlink_metadata(dir.join(uuid.to_string()))
            .unwrap()
            .is_file()
    );
    let data = File::open(std::path::Path::new(&base).join("data")).unwrap();
    let control = File::open(std::path::Path::new(&base).join("control")).unwrap();
    let at = Archive::new(SOURCE).unwrap().checkpoint();
    let read = inspect(SOURCE, at, &data, &control);
    if std::env::var_os("LOUSHANG_HM04_BUSY").is_some() {
        assert_eq!(read.unwrap_err(), journal::Error::Busy);
    } else {
        assert_eq!(read.unwrap().observed(), at);
    }
    println!("did-check");
}
#[test]
fn interprocess_exclusion_until_writer_is_dropped() {
    if std::env::var_os("LOUSHANG_HM04_QUERY_ONLY").is_some() {
        return child_checks_occupied_roots();
    }
    let parent = root();
    let marker = uuid::Uuid::new_v4().to_string();
    File::create_new(parent.path().join(&marker)).unwrap();
    let [data, control] = ["data", "control"].map(|p| {
        let path = parent.path().join(p);
        fs::create_dir(&path).unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o700)).unwrap();
        File::open(path).unwrap()
    });
    let check = |busy: bool| {
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.args([
            "--exact",
            "interprocess_exclusion_until_writer_is_dropped",
            "--nocapture",
        ])
        .env("LOUSHANG_HM04_QUERY_ONLY", parent.path())
        .env("LOUSHANG_HM04_FIXTURE", &marker)
        .env_remove("LOUSHANG_HM04_BUSY");
        if busy {
            cmd.env("LOUSHANG_HM04_BUSY", "yes");
        }
        let result = cmd.output().unwrap();
        assert!(result.status.success(), "{result:?}");
        assert!(String::from_utf8_lossy(&result.stdout).contains("did-check"));
    };
    let writer = Journal::create(SOURCE, &data, &control).unwrap();
    check(true);
    drop(writer);
    check(false);
}
