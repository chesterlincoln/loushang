//! 新进程只获知独立标记和原私有目录，不继承任何写者或准入对象。
#[path = "work_support/mod.rs"]
mod support;

use loushang::{
    harness::model_input::{
        archive::Checkpoint,
        journal::{self, Journal},
    },
    harnesswork::{
        Scope, WorkId,
        rebuild::{Mark, Readback},
    },
    production::handoff::{Book, Status},
};
use std::{
    fs::{self, File},
    io::Read,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::Path,
    process::{Command, Stdio},
};
use support::{input, sample};

const CHILD: &str = "LOUSHANG_TEST_WORK_READBACK";
type Proof = ([u8; 16], [u8; 32], [u8; 32], [u8; 32], u8);

fn verify_cold() {
    let (ledger, digest, seal, initial, stage): Proof =
        serde_json::from_reader(std::io::stdin().take(2048)).unwrap();
    let work = WorkId {
        scope: Scope {
            product: "reports".into(),
            workspace: "lab".into(),
        },
        id: "weekly".into(),
    };
    let mark = Mark {
        ledger,
        digest,
        work,
        sequence: 0,
    };
    let accepted = Readback::open(&mark, &fs::read("accept").unwrap()).unwrap();
    let record = fs::read("attempts").unwrap();
    assert!(Book::restore(&support::accepted(), seal, &record).is_err());
    let restored = Book::restore(&accepted, seal, &record).unwrap();
    let s = sample(1, 9);
    let data = File::open("data").unwrap();
    let control = File::open("control").unwrap();
    let first = Checkpoint {
        count: 0,
        seal: initial,
    };
    let log = journal::inspect(s.source, first, &data, &control).unwrap();
    let states = restored.audit(&[(s.source, &log)]).unwrap();
    assert_eq!(
        states,
        [[Status::IntentOnly, Status::Visible, Status::Confirmed][usize::from(stage)]]
    );
    let mut by_site = restored.by_site(s.source, s.site);
    assert!(by_site.next().unwrap().sample() == &s);
    assert!(by_site.next().is_none());
    assert_eq!(log.observed().count, u32::from(stage != 0));
    assert_eq!(fs::read("attempts").unwrap(), record);
    assert_eq!(restored.freeze().unwrap().seal, seal);
}

// 由独立的测试父进程交付标记。子进程只能读取预置的合成数据。
fn read_in_child(root: &Path, proof: Proof) {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .current_dir(root)
        .env(CHILD, "yes")
        .args(["--exact", "reopen_from_independent_marks"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    serde_json::to_writer(child.stdin.take().unwrap(), &proof).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("1 passed; 0 failed")
    );
}

fn prepare(root: &Path, stage: u8) -> Proof {
    let open = |name: &str| {
        let path = root.join(name);
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        File::open(path).unwrap()
    };
    let s = sample(1, 9);
    let mut log = Journal::create(s.source, &open("data"), &open("control")).unwrap();
    let initial = log.confirmed();
    let accepted = support::accepted_frame();
    let work = Readback::open(&accepted.mark, &accepted.bytes).unwrap();
    let mut book = Book::new(&work).unwrap();
    let p = input("stock-report", 1, "check", "offline");
    book.intent(&s, initial, &p).unwrap();
    if stage > 0 {
        let at = log.append(s.site.id(), &p).unwrap();
        if stage == 2 {
            book.confirm(s.site, at, &p).unwrap();
        }
    }
    let frame = book.freeze().unwrap();
    fs::write(root.join("accept"), accepted.bytes).unwrap();
    fs::write(root.join("attempts"), frame.bytes).unwrap();
    (
        accepted.mark.ledger,
        accepted.mark.digest,
        frame.seal,
        initial.seal,
        stage,
    )
}

#[test]
fn reopen_from_independent_marks() {
    if std::env::var(CHILD).as_deref() == Ok("yes") {
        return verify_cold();
    }
    for stage in 0..=2 {
        let dir = tempfile::Builder::new()
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir()
            .unwrap();
        let proof = prepare(dir.path(), stage);
        read_in_child(dir.path(), proof);
        dir.close().unwrap();
    }
}
