use loushang::harness::review_window::{Reader, Stop};
use loushang::harness::{Action, Binding, Session, State, context::reduction::Cancellation};
use std::{fs, os::unix::fs::PermissionsExt};
use tempfile::TempDir;

fn fixture() -> (TempDir, Binding, Session) {
    let root = tempfile::tempdir().unwrap();
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let binding = Binding {
        session: "review".into(),
        product: "editor".into(),
        model: "desk".into(),
        workspace: "local".into(),
    };
    let s = Session::open(root.path(), binding.clone()).unwrap();
    (root, binding, s)
}
fn append(s: &mut Session, action: Action) {
    let op = format!("mark-{}", s.since(0).unwrap().len());
    assert!(s.apply(&op, action).unwrap().fresh);
}
fn begin(s: &mut Session, task: &str) {
    append(
        s,
        Action::Begin {
            prompt: task.into(),
        },
    );
    append(
        s,
        Action::Assistant {
            text: "check".into(),
            calls: vec![task.into()],
        },
    );
}
fn done(s: &mut Session, task: &str, failed: bool) {
    begin(s, task);
    append(
        s,
        Action::Observe {
            call: task.into(),
            content: format!("page {task}"),
            failed,
        },
    );
    append(
        s,
        Action::Finish {
            success: true,
            reason: "closed".into(),
        },
    );
}
fn propose(s: &mut Session, task: &str) {
    begin(s, task);
    append(
        s,
        Action::Propose {
            call: task.into(),
            summary: "assign".into(),
            version: "v".into(),
            expires: 18,
        },
    );
}
#[tokio::test]
async fn retain_pending_and_all_tool_pairs() {
    let (d, b, mut s) = fixture();
    done(&mut s, "a", false);
    done(&mut s, "b", false);
    propose(&mut s, "c");
    let r = Reader::new(d.path(), b.clone());
    let c = Cancellation::new();
    let v = r.confirm(r.prepare(8, &c).await.unwrap()).unwrap();
    assert_eq!(
        v.fold().records,
        4,
        "retain the largest complete suffix that fits"
    );
    assert_eq!(v.fold().turns, 1);
    let original = s.since(0).unwrap();
    assert_eq!(v.original().unwrap(), original);
    assert_eq!(v.visible().unwrap(), &original[4..]);
    assert_eq!(s.state(), &State::Pending(11));
    drop(s);
    let next = Reader::new(d.path(), b.clone());
    let again = next.confirm(next.prepare(8, &c).await.unwrap()).unwrap();
    assert_eq!(again.visible().unwrap(), v.visible().unwrap());
    assert_eq!(again.original().unwrap(), v.original().unwrap());
    assert_eq!(
        Session::inspect(d.path(), &b).unwrap().unwrap().state(),
        &State::Pending(11)
    );
}
fn decide(s: &mut Session, approve: bool) {
    let proposal = s.since(0).unwrap().len() as u64;
    append(
        s,
        Action::Decide {
            proposal,
            approve,
            version: "v".into(),
            now: 9,
        },
    );
}
fn result(s: &mut Session, failed: bool) {
    append(
        s,
        Action::Result {
            call: "edit".into(),
            content: "complete".into(),
            failed,
        },
    );
}
fn finish(s: &mut Session, success: bool) {
    append(
        s,
        Action::Finish {
            success,
            reason: "checked".into(),
        },
    );
}
#[tokio::test]
async fn reserve_cannot_split_authorized_work() {
    let (d, b, mut s) = fixture();
    let r = Reader::new(d.path(), b);
    let c = Cancellation::new();
    done(&mut s, "a", false);
    propose(&mut s, "edit");
    decide(&mut s, true);
    let long = r.prepare(8, &c).await.unwrap();
    assert_eq!(r.confirm(long).unwrap().fold().records, 0);
    let short = r.confirm(r.prepare(5, &c).await.unwrap()).unwrap();
    assert_eq!(
        (short.fold().turns, short.visible().unwrap()),
        (1, s.since(4).unwrap())
    );
    assert!(matches!(r.prepare(4, &c).await, Err(Stop::Full(5))));
    assert_eq!(s.state(), &State::Executing("edit".into()));
    result(&mut s, false);
    finish(&mut s, true);
    done(&mut s, "c", false);
    let view = r.confirm(r.prepare(5, &c).await.unwrap()).unwrap();
    assert_eq!((view.fold().records, view.fold().turns), (10, 2));
    assert_eq!(view.original().unwrap(), s.since(0).unwrap());
    assert_eq!(view.visible().unwrap(), s.since(10).unwrap());
}
#[tokio::test]
async fn trouble_protects_the_entire_suffix() {
    for mode in ["observe", "denied", "failed", "interrupt", "unfinished"] {
        let (d, b, mut s) = fixture();
        let c = Cancellation::new();
        done(&mut s, "first", false);
        match mode {
            "observe" => done(&mut s, "read", true),
            "denied" => {
                propose(&mut s, "edit");
                decide(&mut s, false);
                finish(&mut s, true);
            }
            "failed" => {
                propose(&mut s, "edit");
                decide(&mut s, true);
                result(&mut s, true);
                finish(&mut s, true);
            }
            "interrupt" => {
                begin(&mut s, "batch");
                append(&mut s, Action::Interrupt);
            }
            "unfinished" => {
                begin(&mut s, "batch");
                finish(&mut s, false);
            }
            _ => unreachable!(),
        }
        done(&mut s, "later", false);
        done(&mut s, "recent", false);
        let suffix = s.since(4).unwrap();
        let minimum = 1 + suffix.len() as u64;
        let r = Reader::new(d.path(), b);
        assert!(
            matches!(r.prepare(minimum-1,&c).await,Err(Stop::Full(n)) if n==u128::from(minimum)),
            "{mode}"
        );
        let window = r.confirm(r.prepare(minimum, &c).await.unwrap()).unwrap();
        assert_eq!(window.visible().unwrap(), suffix, "{mode}");
        assert_eq!(window.fold().turns, 1);
    }
}
#[tokio::test]
async fn single_and_empty_histories_have_exact_minima() {
    let (d, b, mut s) = fixture();
    let r = Reader::new(d.path(), b);
    let c = Cancellation::new();
    let empty = r.confirm(r.prepare(0, &c).await.unwrap()).unwrap();
    assert_eq!(empty.original().unwrap().len(), 0);
    done(&mut s, "only", false);
    assert!(matches!(r.prepare(3, &c).await, Err(Stop::Full(4))));
    let full = r.confirm(r.prepare(4, &c).await.unwrap()).unwrap();
    assert_eq!(full.visible().unwrap(), s.since(0).unwrap());
}
#[tokio::test]
async fn revoke_cancel_and_reauthorize_are_distinct() {
    let (d, b, mut s) = fixture();
    done(&mut s, "one", false);
    let mut r = Reader::new(d.path(), b.clone());
    let other = Reader::new(d.path(), b);
    let c = Cancellation::new();
    let preview = r.prepare(4, &c).await.unwrap();
    assert!(matches!(other.confirm(preview), Err(Stop::Access)));
    let cancelled = r.prepare(4, &c).await.unwrap();
    c.cancel();
    assert!(matches!(r.confirm(cancelled), Err(Stop::Aborted)));
    assert!(matches!(r.prepare(4, &c).await, Err(Stop::Aborted)));
    let active = Cancellation::new();
    let expired = r.prepare(4, &active).await.unwrap();
    r.revoke();
    assert!(matches!(r.confirm(expired), Err(Stop::Access)));
    assert!(matches!(r.prepare(4, &active).await, Err(Stop::Access)));
    assert!(
        other
            .confirm(other.prepare(4, &active).await.unwrap())
            .is_ok()
    );
}
#[tokio::test]
async fn late_approval_invalidates_the_old_view() {
    let (d, b, mut s) = fixture();
    done(&mut s, "one", false);
    propose(&mut s, "edit");
    let r = Reader::new(d.path(), b);
    let c = Cancellation::new();
    let before = r.prepare(5, &c).await.unwrap();
    decide(&mut s, true);
    assert!(matches!(r.confirm(before), Err(Stop::Changed)));
    assert_eq!(s.state(), &State::Executing("edit".into()));
    append(&mut s, Action::Interrupt);
    let after = r.confirm(r.prepare(6, &c).await.unwrap()).unwrap();
    assert_eq!(after.visible().unwrap(), s.since(4).unwrap());
    assert_eq!(s.state(), &State::Unresolved("edit".into()));
}
#[tokio::test]
async fn same_length_replacement_with_new_content_is_detected() {
    let (d, b, mut s) = fixture();
    let (another, other, mut writer) = fixture();
    assert_eq!(b, other);
    done(&mut s, "a", false);
    done(&mut writer, "z", false);
    assert_eq!(s.since(0).unwrap().len(), writer.since(0).unwrap().len());
    let r = Reader::new(d.path(), b);
    let c = Cancellation::new();
    let first = r.prepare(4, &c).await.unwrap();
    let second = r.prepare(4, &c).await.unwrap();
    let other_view = Reader::new(another.path(), other);
    assert!(matches!(other_view.confirm(first), Err(Stop::Access)));
    drop((s, writer));
    let staging_dir = tempfile::tempdir().unwrap();
    let staging = staging_dir.path().join("swap");
    assert!(!staging.exists());
    fs::rename(d.path(), &staging).unwrap();
    fs::rename(another.path(), d.path()).unwrap();
    fs::rename(&staging, another.path()).unwrap();
    assert!(matches!(r.confirm(second), Err(Stop::Changed)));
}

#[tokio::test]
async fn unavailable_source_cannot_yield_a_window() {
    let (dir, binding, mut s) = fixture();
    done(&mut s, "shift", false);
    let r = Reader::new(dir.path(), binding.clone());
    let c = Cancellation::new();
    let saved = r.prepare(4, &c).await.unwrap();
    let mut wrong = binding.clone();
    wrong.workspace.push_str("-other");
    let foreign = Reader::new(dir.path(), wrong);
    assert!(matches!(
        foreign.prepare(4, &c).await,
        Err(Stop::Read(loushang::harness::Error::Binding))
    ));
    drop(s);
    let private = tempfile::tempdir().unwrap();
    let original = private.path().join("original");
    fs::rename(dir.path(), &original).unwrap();
    fs::create_dir(dir.path()).unwrap();
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
    assert!(matches!(r.confirm(saved), Err(Stop::Missing)));
    assert_eq!(
        Session::inspect(original, &binding)
            .unwrap()
            .unwrap()
            .revision(),
        4
    );
}

// A rename is an idle-session record, not part of a finished task.
fn rename(s: &mut Session) {
    let n = s.since(0).unwrap().len() as u64;
    assert!(
        s.rename(&format!("title-{n}"), n, &format!("新名称{n}"))
            .unwrap()
            .fresh
    );
}
#[tokio::test]
async fn metadata_does_not_reopen_a_closed_turn() {
    for (label, min, folded, turns) in [
        ("between", 3, 4, 1),
        ("first", 9, 0, 0),
        ("last", 6, 4, 1),
        ("only", 2, 0, 0),
        ("successive", 11, 4, 1),
        ("before", 1, 0, 0),
    ] {
        let (dir, binding, mut s) = fixture();
        match label {
            "between" => {
                done(&mut s, "a", false);
                rename(&mut s);
                append(
                    &mut s,
                    Action::Begin {
                        prompt: "current".into(),
                    },
                );
            }
            "first" => {
                rename(&mut s);
                done(&mut s, "a", false);
                done(&mut s, "b", false);
            }
            "last" => {
                done(&mut s, "a", false);
                done(&mut s, "b", false);
                rename(&mut s);
            }
            "successive" => {
                done(&mut s, "a", false);
                rename(&mut s);
                rename(&mut s);
                done(&mut s, "b", false);
                done(&mut s, "c", false);
            }
            "only" => {
                rename(&mut s);
                rename(&mut s);
            }
            "before" => rename(&mut s),
            _ => unreachable!(),
        }
        let original = s.since(0).unwrap().to_vec();
        let cancel = Cancellation::new();
        let read = || async {
            let reader = Reader::new(dir.path(), binding.clone());
            let draft = reader
                .prepare(min, &cancel)
                .await
                .unwrap_or_else(|e| panic!("{label} minimum {min} got {e:?}"));
            let window = reader.confirm(draft).unwrap();
            assert_eq!(
                (window.fold().records, window.fold().turns),
                (folded, turns),
                "{label}"
            );
            assert_eq!(window.original().unwrap(), original);
            assert_eq!(window.visible().unwrap(), &original[folded..]);
            assert!(
                matches!(reader.prepare(min-1,&cancel).await,Err(Stop::Full(n)) if n==u128::from(min)),
                "{label}"
            );
            let plain = reader
                .confirm(
                    reader
                        .prepare(original.len() as u64, &cancel)
                        .await
                        .unwrap(),
                )
                .unwrap();
            assert_eq!(plain.visible().unwrap(), original);
        };
        read().await;
        drop(s);
        read().await;
    }
}

#[tokio::test]
async fn a_branch_cannot_look_like_an_empty_root() {
    use loushang::harness::{ForkPoint, SessionDirectory};
    let (dir, mut binding, mut writer) = fixture();
    done(&mut writer, "root", false);
    drop(writer);
    let directory = SessionDirectory::scan(dir.path()).unwrap();
    let item = directory.summary(&binding.session).unwrap();
    let branch = directory.fork(&item, ForkPoint::Tip, "branch").unwrap();
    assert!(branch.since(0).unwrap().is_empty());
    assert_eq!(branch.ancestry().len(), 1);
    binding.session = "branch".into();
    let reader = Reader::new(dir.path(), binding);
    assert!(matches!(
        reader.prepare(10, &Cancellation::new()).await,
        Err(Stop::Unsupported)
    ));
}

#[tokio::test]
async fn recheck_directory_before_handing_out_history() {
    use loushang::harness::Error;
    let (dir, binding, mut writer) = fixture();
    done(&mut writer, "private", false);
    drop(writer);
    let reader = Reader::new(dir.path(), binding.clone());
    let signal = Cancellation::new();
    let draft = reader.prepare(4, &signal).await.unwrap();
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o710)).unwrap();
    assert!(matches!(
        reader.confirm(draft),
        Err(Stop::Read(Error::Denied))
    ));
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let new_reader = Reader::new(dir.path(), binding);
    let new_draft = new_reader.prepare(4, &signal).await.unwrap();
    assert_eq!(
        new_reader
            .confirm(new_draft)
            .unwrap()
            .visible()
            .unwrap()
            .len(),
        4
    );
}

#[tokio::test]
async fn a_report_after_interruption_cannot_hide_the_incident() {
    use loushang::harness::Disposition;
    let (dir, binding, mut s) = fixture();
    done(&mut s, "first", false);
    propose(&mut s, "edit");
    decide(&mut s, true);
    let report = s.take_execution().unwrap().confirm(Disposition::NotStarted);
    append(&mut s, Action::Interrupt);
    append(
        &mut s,
        Action::Note {
            note: "observed".into(),
        },
    );
    assert!(s.reconcile("report", &report).unwrap().fresh);
    done(&mut s, "next", false);
    done(&mut s, "last", false);
    let reader = Reader::new(dir.path(), binding);
    let signal = Cancellation::new();
    let view = reader
        .confirm(reader.prepare(16, &signal).await.unwrap())
        .unwrap();
    assert_eq!(view.visible().unwrap(), s.since(4).unwrap());
    assert!(matches!(
        reader.prepare(15, &signal).await,
        Err(Stop::Full(16))
    ));
}

#[tokio::test]
async fn every_capacity_respects_whole_turn_boundaries() {
    // Four complete turns of lengths 2, 6, 4, 2. No decision depends on
    // the implementation's grouping or estimates.
    let (dir, binding, mut s) = fixture();
    append(
        &mut s,
        Action::Begin {
            prompt: "early".into(),
        },
    );
    finish(&mut s, true);
    propose(&mut s, "edit");
    decide(&mut s, true);
    result(&mut s, false);
    finish(&mut s, true);
    done(&mut s, "book", false);
    append(
        &mut s,
        Action::Begin {
            prompt: "late".into(),
        },
    );
    finish(&mut s, true);
    let reader = Reader::new(dir.path(), binding);
    let signal = Cancellation::new();
    let log = s.since(0).unwrap();
    assert_eq!(log.len(), 14);
    for target in (0..=15).chain([u64::MAX]) {
        let expected = [(14, 0, 0), (13, 2, 1), (7, 8, 2), (3, 12, 3)]
            .into_iter()
            .find(|(minimum, ..)| *minimum <= target);
        let draft = reader.prepare(target, &signal).await;
        let Some((_, count, turns)) = expected else {
            assert!(matches!(draft, Err(Stop::Full(3))));
            continue;
        };
        let window = reader.confirm(draft.unwrap()).unwrap();
        assert_eq!((window.fold().records, window.fold().turns), (count, turns));
        assert_eq!(window.visible().unwrap(), &log[count..]);
        assert_eq!(window.original().unwrap(), log);
    }
}

#[test]
fn errors_retain_their_classification_without_history() {
    use loushang::harness::{Error, context::reduction};
    use std::error::Error as _;

    let read = Stop::Read(Error::Denied);
    let plan = Stop::Plan(reduction::Error::Busy);
    assert_eq!(read.source().unwrap().downcast_ref(), Some(&Error::Denied));
    assert_eq!(
        plan.source().unwrap().downcast_ref(),
        Some(&reduction::Error::Busy)
    );
    assert!(Stop::Full(4).source().is_none());
    assert_eq!(read.to_string(), "review: Read(Denied)");
}
