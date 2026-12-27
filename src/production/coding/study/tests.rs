use super::*;
use crate::hosting::{WorkspaceRoots, discovery::Query};
use std::{cell::Cell, fs, os::unix::fs::PermissionsExt};

thread_local! {
    static CANCEL: Cell<bool> = const { Cell::new(false) };
}

// 同步操作保持在测试线程。只在本地工作完成、结果即将返回时注入一次取消。
pub(super) fn after_io(stop: &Cancellation) {
    if CANCEL.take() {
        stop.cancel();
    }
}

fn fixture() -> (tempfile::TempDir, tempfile::TempDir, Project) {
    let repo = tempfile::tempdir().unwrap();
    let state = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    fs::write(repo.path().join("a.rs"), "hit\nold\n").unwrap();
    let roots = WorkspaceRoots::open(repo.path(), state.path(), &[]).unwrap();
    let task = Project::open(&roots, "解释").unwrap();
    (repo, state, task)
}

fn open<'a>(scope: &'a Scope<'_>, file: &'a Found, stop: &Cancellation) -> (Study<'a>, ToolCall) {
    let digest = scope
        .discovery()
        .read_lines(file, 1..=1, stop)
        .unwrap()
        .digest();
    let study = scope
        .select(
            &[Window {
                file,
                lines: 1..=1,
                digest,
            }],
            stop,
        )
        .unwrap();
    let call = ToolCall {
        id: "one".into(),
        name: NAME.into(),
        arguments: json!({"path":"a.rs","start":1,"end":1,"version":study.sources[0].version}),
    };
    (study, call)
}

fn denied(study: &Study<'_>, call: &ToolCall, code: &str) {
    let Request::Observed(out) = study.inspect(call) else {
        panic!("unexpected proposal")
    };
    assert!(out.failed);
    let data: Value = serde_json::from_str(&out.content).unwrap();
    assert_eq!(data["code"], code);
    assert!(!out.content.contains("hit"));
}

#[test]
fn matching_slice_and_current_metadata_cannot_replace_the_original_digest() {
    let (repo, _state, task) = fixture();
    let scope = Scope::open(&task, ".", &["rs"]).unwrap();
    let stop = Cancellation::new();
    let search = scope.discovery();
    let report = search.inspect(Query::Path("a.rs"), &stop).unwrap();
    let (mut study, call) = open(&scope, &report.files()[0], &stop);
    fs::write(repo.path().join("a.rs"), "hit\nnew\n").unwrap();
    // 仅测试层换入新候选，故意使 R35 的对象检查通过，保留首次核准的整文摘要。
    let fresh = search.inspect(Query::Path("a.rs"), &stop).unwrap();
    let file = &fresh.files()[0];
    let actual = search.read_lines(file, 1..=1, &stop).unwrap();
    assert_eq!(actual.text(), "hit\n");
    assert_ne!(actual.digest(), study.sources[0].digest);
    study.sources[0].file = file;
    denied(&study, &call, "stale");
}

#[test]
fn cancellation_discards_completed_text_and_unpublished_file_tools() {
    let (repo, _state, task) = fixture();
    let scope = Scope::open(&task, ".", &["rs"]).unwrap();
    let stop = Cancellation::new();
    let report = scope.discovery().inspect(Query::List, &stop).unwrap();
    let (study, call) = open(&scope, &report.files()[0], &stop);
    CANCEL.set(true);
    denied(&study, &call, "cancelled");
    assert!(stop.is_cancelled());
    let other = Cancellation::new();
    let (study, _) = open(&scope, &report.files()[0], &other);
    fs::write(repo.path().join("b.rs"), "full").unwrap();
    let approved = [Grant {
        path: "b.rs".into(),
        writable: false,
    }];
    CANCEL.set(true);
    let result = study.with_files(
        Profile::ReadOnly,
        &approved,
        approved.to_vec(),
        Registry::new(&[]).unwrap(),
    );
    assert!(other.is_cancelled());
    assert!(matches!(result, Err(Error::Cancelled)));
}
