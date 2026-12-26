use loushang::harness::{Action, Binding, Entry, Error, Session, State};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;
use tempfile::TempDir;

fn fixture() -> (TempDir, Binding) {
    let dir = tempfile::tempdir().unwrap();
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let binding = Binding {
        session: "preview-1".into(),
        product: "coding".into(),
        workspace: "worktree-1".into(),
        model: "local/model".into(),
    };
    (dir, binding)
}

// Include file identities and modification times to detect an identical rewrite.
// Access times may change on a read.
#[derive(Debug, Eq, PartialEq)]
struct FileImage {
    inode: u64,
    modified: std::time::SystemTime,
    bytes: Vec<u8>,
}

fn files(dir: &Path) -> BTreeMap<OsString, FileImage> {
    fs::read_dir(dir)
        .unwrap()
        .map(|item| {
            let item = item.unwrap();
            let meta = item.metadata().unwrap();
            (
                item.file_name(),
                FileImage {
                    inode: meta.ino(),
                    modified: meta.modified().unwrap(),
                    bytes: fs::read(item.path()).unwrap(),
                },
            )
        })
        .collect()
}

fn begin() -> Action {
    Action::Begin {
        prompt: "Update the report".into(),
    }
}

fn approval() -> Action {
    Action::Decide {
        proposal: 3,
        approve: true,
        version: "report-v1".into(),
        now: 10,
    }
}

fn pending(dir: &Path, binding: &Binding) -> Session {
    let mut writer = Session::open(dir, binding.clone()).unwrap();
    writer.apply("begin", begin()).unwrap();
    writer
        .apply(
            "plan",
            Action::Assistant {
                text: "Write report".into(),
                calls: vec!["write".into()],
            },
        )
        .unwrap();
    writer
        .apply(
            "offer",
            Action::Propose {
                call: "write".into(),
                summary: "Update report".into(),
                version: "report-v1".into(),
                expires: 20,
            },
        )
        .unwrap();
    writer
}

#[test]
fn absence_and_an_empty_session_are_distinct_and_inspection_preserves_writer_exclusion() {
    let (dir, binding) = fixture();
    assert!(Session::inspect(dir.path(), &binding).unwrap().is_none());
    assert!(files(dir.path()).is_empty());

    let mut writer = Session::open(dir.path(), binding.clone()).unwrap();
    let before = files(dir.path());
    let empty = Session::inspect(dir.path(), &binding).unwrap().unwrap();
    assert_eq!(empty.binding(), &binding);
    assert_eq!(empty.state(), &State::Idle);
    assert_eq!(empty.revision(), 0);
    assert!(empty.since(0).unwrap().is_empty());
    assert_eq!(empty.since(1), Err(Error::Invalid));
    assert!(empty.find("begin").is_none());
    assert_eq!(files(dir.path()), before);
    assert!(matches!(
        Session::open(dir.path(), binding.clone()),
        Err(Error::Busy)
    ));

    writer.apply("begin", begin()).unwrap();
    let current = Session::inspect(dir.path(), &binding).unwrap().unwrap();
    assert_eq!(current.state(), &State::Running);
    assert_eq!(current.revision(), 1);
    assert_eq!(empty.revision(), 0);
    assert_eq!(empty.state(), &State::Idle);
    assert!(empty.find("begin").is_none());
}

#[test]
fn operation_lookup_and_cursor_use_one_fixed_history() {
    let (dir, binding) = fixture();
    let mut writer = pending(dir.path(), &binding);
    let before = files(dir.path());
    let view = Session::inspect(dir.path(), &binding).unwrap().unwrap();
    assert_eq!(view.revision(), 3);
    assert_eq!(view.state(), &State::Pending(3));
    assert_eq!(
        view.find("begin"),
        Some(&Entry {
            sequence: 1,
            op: "begin".into(),
            action: begin()
        })
    );
    for id in ["", "Begin", "beg", "begin ", "decide"] {
        assert_eq!(view.find(id), None);
    }
    let history = writer.since(0).unwrap().to_vec();
    for cursor in 0..=3 {
        assert_eq!(view.since(cursor).unwrap(), &history[cursor as usize..]);
    }
    for future in [4, 1 << 32, u64::MAX] {
        assert_eq!(view.since(future), Err(Error::Invalid));
    }
    assert_eq!(files(dir.path()), before);
    assert_eq!(writer.state(), &State::Pending(3));
    let permit = writer.apply("decide", approval()).unwrap();
    assert!(permit.permits_execution());
    assert_eq!(view.since(0).unwrap(), history);
    assert_eq!(view.state(), &State::Pending(3));
    assert_eq!(view.revision(), 3);
    assert_eq!(view.find("decide"), None);

    let newer = Session::inspect(dir.path(), &binding).unwrap().unwrap();
    assert_eq!(newer.revision(), 4);
    let decision = newer.find("decide").unwrap();
    assert_eq!(decision.action, approval());
    assert_eq!(
        newer.since(view.revision()).unwrap(),
        std::slice::from_ref(decision)
    );
    let retry = writer.apply("decide", decision.action.clone()).unwrap();
    assert_eq!(retry.sequence, permit.sequence);
    assert!(!retry.fresh);
    assert!(!retry.permits_execution());
    assert_eq!(writer.apply("decide", begin()), Err(Error::Conflict));
}

#[test]
fn mismatched_bindings_never_return_history_or_disturb_the_live_writer() {
    let (dir, binding) = fixture();
    let mut writer = pending(dir.path(), &binding);
    let before = files(dir.path());
    for other in [
        Binding {
            product: "design".into(),
            ..binding.clone()
        },
        Binding {
            model: "other/model".into(),
            ..binding.clone()
        },
        Binding {
            workspace: "worktree-2".into(),
            ..binding.clone()
        },
    ] {
        assert!(matches!(
            Session::inspect(dir.path(), &other),
            Err(Error::Binding)
        ));
    }
    let absent = Binding {
        session: "preview-2".into(),
        ..binding.clone()
    };
    assert!(Session::inspect(dir.path(), &absent).unwrap().is_none());
    assert_eq!(files(dir.path()), before);
    assert_eq!(writer.state(), &State::Pending(3));
    assert!(
        writer
            .apply("decide", approval())
            .unwrap()
            .permits_execution()
    );
}

#[test]
fn offline_pending_stays_pending_until_a_writer_recovers_it() {
    let (dir, binding) = fixture();
    drop(pending(dir.path(), &binding));
    let before = files(dir.path());
    let view = Session::inspect(dir.path(), &binding).unwrap().unwrap();
    assert_eq!(view.state(), &State::Pending(3));
    assert_eq!(view.revision(), 3);
    assert_eq!(files(dir.path()), before);

    let mut writer = Session::open(dir.path(), binding.clone()).unwrap();
    assert_eq!(writer.state(), &State::Idle);
    let tail = writer.since(3).unwrap();
    assert_eq!(tail.len(), 1);
    assert_eq!(tail[0].action, Action::Interrupt);
    assert!(writer.apply("decide", approval()).is_err());
    assert_eq!(view.state(), &State::Pending(3));
    assert!(view.since(3).unwrap().is_empty());
}

#[test]
fn inspecting_an_interrupted_execution_neither_recovers_it_nor_renews_permission() {
    let (dir, binding) = fixture();
    let mut writer = pending(dir.path(), &binding);
    assert!(
        writer
            .apply("decide", approval())
            .unwrap()
            .permits_execution()
    );
    drop(writer);
    let before = files(dir.path());
    let view = Session::inspect(dir.path(), &binding).unwrap().unwrap();
    assert_eq!(view.state(), &State::Executing("write".into()));
    assert_eq!(view.revision(), 4);
    let decision = view.find("decide").unwrap();
    assert_eq!(decision.sequence, 4);
    assert_eq!(decision.action, approval());
    assert_eq!(files(dir.path()), before);

    let mut recovered = Session::open(dir.path(), binding.clone()).unwrap();
    assert_eq!(recovered.state(), &State::Unresolved("write".into()));
    let retry = recovered
        .apply(&decision.op, decision.action.clone())
        .unwrap();
    assert_eq!(retry.sequence, 4);
    assert!(!retry.fresh);
    assert!(!retry.permits_execution());
    let latest = Session::inspect(dir.path(), &binding).unwrap().unwrap();
    assert_eq!(latest.state(), &State::Unresolved("write".into()));
    assert_eq!(latest.revision(), 5);
    assert_eq!(latest.since(4).unwrap()[0].action, Action::Interrupt);
    assert_eq!(latest.find("decide"), Some(decision));
    assert_eq!(view.state(), &State::Executing("write".into()));
    assert_eq!(view.revision(), 4);
}
