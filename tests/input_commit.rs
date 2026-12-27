use loushang::harness::{
    Action::*,
    Binding, Error, ForkPoint, Session, SessionDirectory, State,
    inputs::{
        Change,
        Lane::{self, *},
        Request,
        Status::*,
    },
};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};
fn root() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}
fn id() -> Binding {
    Binding {
        session: "review".into(),
        product: "plan".into(),
        workspace: "local".into(),
        model: "reader".into(),
    }
}
use loushang::harness::inputs::Checkpoint;
fn take(path: &Path, known: &Checkpoint) -> std::result::Result<Session, Error> {
    let d = SessionDirectory::scan(path)?;
    let item = d.summary("review")?;
    if item.binding() != &id() {
        return Err(Error::Binding);
    }
    d.prepare_resume(&item)?.resume_at_inputs(known)
}
fn open(path: &Path) -> Session {
    Session::open(path, id()).unwrap()
}
fn begin(s: &mut Session) {
    s.apply(
        "plan",
        Begin {
            prompt: "inventory".into(),
        },
    )
    .unwrap();
}
fn start(path: &Path) -> Session {
    let mut s = open(path);
    s.create_inputs().unwrap();
    begin(&mut s);
    s
}
fn offer(id: &str, lane: Lane) -> Request {
    Request {
        id: id.into(),
        operator: "member".into(),
        change: Change::Submit {
            lane,
            configuration: "one".into(),
            text: "same text".into(),
        },
    }
}
fn withdraw(id: &str) -> Request {
    Request {
        id: format!("withdraw-{id}"),
        operator: "member".into(),
        change: Change::Withdraw { target: id.into() },
    }
}
fn add(s: &mut Session, r: &Request) {
    let v = s.inputs().unwrap();
    assert!(s.change_inputs(&v, r.clone()).unwrap().fresh);
}
fn reply(s: &mut Session, id: &str, calls: &[&str]) {
    s.apply(
        id,
        Assistant {
            text: "ready".into(),
            calls: calls.iter().copied().map(String::from).collect(),
        },
    )
    .unwrap();
}

#[test]
fn precedence_one_per_boundary_and_original_text_survive_reopen() {
    let dir = root();
    let mut s = start(dir.path());
    let (later, one, two) = (
        offer("later", FollowUp),
        offer("one", Steering),
        offer("two", Steering),
    );
    for r in [&later, &one, &two] {
        add(&mut s, r);
    }
    let v = s.inputs().unwrap();
    assert_eq!(s.commit_input(&v, &one), Err(Error::State));
    reply(&mut s, "reply", &[]);
    assert_eq!(s.commit_input(&v, &one), Err(Error::Stale));
    let v = s.inputs().unwrap();
    assert_eq!(v.next(Steering).unwrap().position, 2);
    assert_eq!(s.commit_input(&v, &later), Err(Error::State));
    assert_eq!(s.commit_input(&v, &two), Err(Error::State));
    let mut changed = one.clone();
    if let Change::Submit { configuration, .. } = &mut changed.change {
        *configuration = "changed".into();
    }
    assert_eq!(s.commit_input(&v, &changed), Err(Error::Conflict));
    assert_eq!(s.commit_input(&v, &one), Ok(3));
    assert_eq!(v.status("one"), Some(Queued));
    assert_eq!(s.commit_input(&v, &one), Err(Error::Stale));
    let v = s.inputs().unwrap();
    assert_eq!(v.status("one"), Some(Committed(3)));
    assert_eq!(s.change_inputs(&v, withdraw("one")), Err(Error::State));
    assert_eq!(s.commit_input(&v, &two), Err(Error::State));
    let copied = s.since(2).unwrap()[0].action.clone();
    assert_eq!(s.apply("forged", copied), Err(Error::Denied));
    reply(&mut s, "next", &[]);
    let v = s.inputs().unwrap();
    assert_eq!(s.commit_input(&v, &two), Ok(5));
    reply(&mut s, "next2", &[]);
    let v = s.inputs().unwrap();
    assert_eq!(s.commit_input(&v, &later), Ok(7));
    drop(s);
    let mut s = take(dir.path(), &v.checkpoint()).unwrap();
    let v = s.inputs().unwrap();
    assert_eq!(
        v.committed()
            .map(|(n, r)| (n, r.position))
            .collect::<Vec<_>>(),
        [(3, 2), (5, 3), (7, 1)]
    );
    assert!(v.committed().next().unwrap().1.request == one);
    assert_eq!(s.commit_input(&v, &later), Err(Error::State));
    assert!(v.next(Steering).is_none());
    assert_eq!(s.since(7).unwrap()[0].action, Interrupt);
    drop(s);
    let d = SessionDirectory::scan(dir.path()).unwrap();
    let summary = d.summary("review").unwrap();
    assert_eq!(
        d.fork(&summary, ForkPoint::Tip, "copy").err(),
        Some(Error::Version)
    );
}

#[test]
fn withdrawn_before_commit_and_approval_in_progress() {
    let dir = root();
    let mut s = start(dir.path());
    let a = offer("a", Steering);
    let b = offer("b", Steering);
    let f = offer("f", FollowUp);
    for r in [&a, &b, &f] {
        add(&mut s, r);
    }
    reply(&mut s, "tools", &["first", "second"]);
    let v = s.inputs().unwrap();
    add(&mut s, &withdraw("a"));
    assert_eq!(s.commit_input(&v, &a), Err(Error::Stale));
    s.apply(
        "read",
        Observe {
            call: "first".into(),
            content: "ok".into(),
            failed: false,
        },
    )
    .unwrap();
    let v = s.inputs().unwrap();
    assert_eq!(s.commit_input(&v, &b), Err(Error::State));
    s.apply(
        "ask",
        Propose {
            call: "second".into(),
            version: "v".into(),
            summary: "publish".into(),
            expires: 10,
        },
    )
    .unwrap();
    let v = s.inputs().unwrap();
    assert_eq!(s.commit_input(&v, &b), Err(Error::State));
    s.apply(
        "accept",
        Decide {
            proposal: 4,
            approve: true,
            version: "v".into(),
            now: 1,
        },
    )
    .unwrap();
    let v = s.inputs().unwrap();
    assert_eq!(s.commit_input(&v, &b), Err(Error::State));
    s.apply(
        "done",
        Result {
            call: "second".into(),
            content: "ok".into(),
            failed: false,
        },
    )
    .unwrap();
    let v = s.inputs().unwrap();
    assert_eq!(s.commit_input(&v, &a), Err(Error::State));
    assert_eq!(s.commit_input(&v, &b), Ok(7));
    reply(&mut s, "tools2", &["last"]);
    s.apply(
        "finish",
        Observe {
            call: "last".into(),
            content: "ok".into(),
            failed: false,
        },
    )
    .unwrap();
    let v = s.inputs().unwrap();
    assert_eq!(s.commit_input(&v, &f), Err(Error::State));
    assert_eq!(v.status("a"), Some(Withdrawn(4)));
}
#[test]
fn cold_takeover_after_process_exit() {
    if let Some(path) = std::env::var_os("HR09_PRIVATE_CHILD") {
        let mut s = start(Path::new(&path));
        let r = offer("request", Steering);
        add(&mut s, &r);
        let mark = s.inputs().unwrap().checkpoint();
        println!(
            "progress {}",
            serde_json::to_string(&(mark.identity, mark.position, mark.digest)).unwrap()
        );
        let stage = std::env::var("HR09_STAGE").unwrap();
        if stage == "admit" {
            std::process::exit(71)
        }
        reply(&mut s, "tools", &["lookup"]);
        s.apply(
            "checked",
            Observe {
                call: "lookup".into(),
                content: "found".into(),
                failed: false,
            },
        )
        .unwrap();
        if stage == "result" {
            std::process::exit(72)
        }
        let v = s.inputs().unwrap();
        assert_eq!(s.commit_input(&v, &r), Ok(4));
        std::process::exit(73)
    }
    for (stage, exit, count) in [("admit", 71, 1), ("result", 72, 3), ("commit", 73, 4)] {
        let dir = root();
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "cold_takeover_after_process_exit", "--nocapture"])
            .env("HR09_PRIVATE_CHILD", dir.path())
            .env("HR09_STAGE", stage)
            .output()
            .unwrap();
        assert_eq!(status.status.code(), Some(exit));
        let report = String::from_utf8(status.stdout).unwrap();
        let saved = report
            .lines()
            .find_map(|l| l.strip_prefix("progress "))
            .unwrap();
        let (identity, position, digest) = serde_json::from_str(saved).unwrap();
        let mut s = take(
            dir.path(),
            &Checkpoint {
                identity,
                position,
                digest,
            },
        )
        .unwrap();
        assert_eq!(s.state(), &State::Idle);
        assert_eq!(s.since(0).unwrap().len(), count + 1);
        assert_eq!(s.since(count as u64).unwrap()[0].action, Interrupt);
        assert_eq!(
            s.since(0)
                .unwrap()
                .iter()
                .filter(|e| e.op == "checked")
                .count(),
            usize::from(count >= 3)
        );
        let expected = if count == 4 { Committed(4) } else { Held };
        assert_eq!(s.inputs().unwrap().status("request"), Some(expected));
        s.apply(
            "new",
            Begin {
                prompt: "other".into(),
            },
        )
        .unwrap();
        reply(&mut s, "ok", &[]);
        let v = s.inputs().unwrap();
        assert!(v.next(Steering).is_none());
        assert_eq!(
            s.commit_input(&v, &offer("request", Steering)),
            Err(Error::State)
        );
        let result = s.change_inputs(&v, withdraw("request"));
        if count == 4 {
            assert_eq!(result, Err(Error::State));
        } else {
            assert!(result.unwrap().fresh);
        }
        eprintln!("stage={stage} exit={exit} history={count} {expected:?}");
    }
}

#[test]
fn absence_or_rollback_prevents_even_automatic_interruption() {
    let dir = root();
    let mut s = start(dir.path());
    let r = offer("request", Steering);
    add(&mut s, &r);
    let queue = dir.path().join("review.inputs");
    let old = fs::read(&queue).unwrap();
    add(&mut s, &offer("later", FollowUp));
    reply(&mut s, "ok", &[]);
    let v = s.inputs().unwrap();
    assert_eq!(s.commit_input(&v, &r), Ok(3));
    drop(s);
    let log = dir.path().join("review.json");
    let original = fs::read(&log).unwrap();
    let correct = fs::read(&queue).unwrap();
    fs::write(&queue, old).unwrap();
    assert_eq!(
        take(dir.path(), &v.checkpoint()).err(),
        Some(Error::Corrupt)
    );
    assert_eq!(original, fs::read(&log).unwrap());
    let hold = dir.path().join("moved");
    fs::rename(&queue, &hold).unwrap();
    assert_eq!(take(dir.path(), &v.checkpoint()).err(), Some(Error::Stale));
    assert_eq!(original, fs::read(&log).unwrap());
    fs::rename(&hold, &queue).unwrap();
    fs::write(&queue, correct).unwrap();
    let mut s = take(dir.path(), &v.checkpoint()).unwrap();
    assert_eq!(s.inputs().unwrap().status("request"), Some(Committed(3)));
}
#[test]
fn equal_length_other_queue_is_not_the_committed_origin() {
    let root_a = root();
    let root_b = root();
    let mut a = start(root_a.path());
    let mut b = start(root_b.path());
    let r = offer("same", Steering);
    for s in [&mut a, &mut b] {
        add(s, &r);
        reply(s, "reply", &[]);
    }
    let va = a.inputs().unwrap();
    let vb = b.inputs().unwrap();
    assert_eq!(a.commit_input(&vb, &r), Err(Error::Stale));
    assert_eq!(a.commit_input(&va, &r), Ok(3));
    drop(a);
    drop(b);
    let q = root_a.path().join("review.inputs");
    fs::write(q, fs::read(root_b.path().join("review.inputs")).unwrap()).unwrap();
    assert_eq!(
        take(root_a.path(), &va.checkpoint()).err(),
        Some(Error::Corrupt)
    );
}

#[test]
fn later_withdrawal_does_not_change_earlier_selection() {
    let dir = root();
    let mut s = start(dir.path());
    let first = offer("first", Steering);
    add(&mut s, &first);
    reply(&mut s, "reply", &[]);
    let view = s.inputs().unwrap();
    assert_eq!(s.commit_input(&view, &first), Ok(3));
    add(&mut s, &offer("second", Steering));
    add(&mut s, &withdraw("second"));
    drop(s);
    let before = fs::read(dir.path().join("review.json")).unwrap();
    assert_eq!(
        take(dir.path(), &view.checkpoint()).err(),
        Some(Error::Stale)
    );
    assert_eq!(before, fs::read(dir.path().join("review.json")).unwrap());
    let directory = SessionDirectory::scan(dir.path()).unwrap();
    let item = directory.summary("review").unwrap();
    let selection = directory.prepare_resume(&item).unwrap();
    let preview = selection.preview_inputs(&view.checkpoint()).unwrap();
    assert_eq!(preview.status("first"), Some(Committed(3)));
    assert_eq!(preview.status("second"), Some(Withdrawn(3)));
    let mut s = selection.resume_at_inputs(&preview.checkpoint()).unwrap();
    let now = s.inputs().unwrap();
    assert_eq!(now.status("first"), Some(Committed(3)));
    assert_eq!(now.status("second"), Some(Withdrawn(3)));
    assert_eq!(s.change_inputs(&now, withdraw("first")), Err(Error::State));
}

#[test]
fn branch_with_own_queue_is_outside_this_format() {
    let dir = root();
    let mut s = start(dir.path());
    s.apply(
        "end",
        Finish {
            success: false,
            reason: "stop".into(),
        },
    )
    .unwrap();
    drop(s);
    let d = SessionDirectory::scan(dir.path()).unwrap();
    let summary = d.summary("review").unwrap();
    let mut branch = d.fork(&summary, ForkPoint::Tip, "branch").unwrap();
    branch.create_inputs().unwrap();
    begin(&mut branch);
    let r = offer("branch", Steering);
    add(&mut branch, &r);
    reply(&mut branch, "reply", &[]);
    let v = branch.inputs().unwrap();
    assert_eq!(branch.commit_input(&v, &r), Err(Error::Version));
    assert_eq!(branch.inputs().unwrap().status("branch"), Some(Queued));
}
#[test]
fn active_history_is_never_a_retirement_marker() {
    let dir = root();
    let mut s = start(dir.path());
    let r = offer("keep", Steering);
    add(&mut s, &r);
    reply(&mut s, "answer", &[]);
    let view = s.inputs().unwrap();
    assert_eq!(s.commit_input(&view, &r), Ok(3));
    s.apply(
        "finish",
        Finish {
            success: false,
            reason: "interrupted".into(),
        },
    )
    .unwrap();
    let mark = s.inputs().unwrap().checkpoint();
    drop(s);
    let d = SessionDirectory::scan(dir.path()).unwrap();
    assert_eq!(d.retirement("review"), Ok(None));
    let summary = d.summary("review").unwrap();
    assert_eq!(
        d.retire(&summary, "cleanup", Some(&mark)),
        Err(Error::State)
    );
    fs::rename(dir.path().join("review.inputs"), dir.path().join("held")).unwrap();
    assert_eq!(d.retire(&summary, "cleanup", None), Err(Error::State));
    assert_eq!(d.summary("review").unwrap().revision(), 4);
}

#[test]
fn all_withdrawn_remains_retirable_in_the_old_format() {
    let dir = root();
    let mut s = start(dir.path());
    let r = offer("unused", Steering);
    add(&mut s, &r);
    let w = withdraw("unused");
    add(&mut s, &w);
    reply(&mut s, "answer", &[]);
    let v = s.inputs().unwrap();
    assert_eq!(s.commit_input(&v, &w), Err(Error::State));
    let mark = v.checkpoint();
    s.apply(
        "done",
        Finish {
            success: true,
            reason: "done".into(),
        },
    )
    .unwrap();
    drop(s);
    let d = SessionDirectory::scan(dir.path()).unwrap();
    let summary = d.summary("review").unwrap();
    let saved = d.retire(&summary, "cleanup", Some(&mark)).unwrap();
    assert_eq!(d.retirement("review"), Ok(Some(saved)));
    assert_eq!(Session::open(dir.path(), id()).err(), Some(Error::Version));
}
#[test]
fn checkpoint_before_recovery() {
    for kept in 1..=3 {
        let dir = root();
        let mut s = start(dir.path());
        let path = dir.path().join("review.inputs");
        let log = dir.path().join("review.json");
        let a = offer("a", Steering);
        add(&mut s, &a);
        reply(&mut s, "reply", &[]);
        let v = s.inputs().unwrap();
        assert_eq!(s.commit_input(&v, &a), Ok(3));
        let q1 = fs::read(&path).unwrap();
        add(&mut s, &offer("b", Steering));
        let q2 = fs::read(&path).unwrap();
        add(&mut s, &withdraw("b"));
        let q3 = fs::read(&path).unwrap();
        let known = s.inputs().unwrap().checkpoint();
        drop(s);
        let old = fs::read(&log).unwrap();
        let directory = SessionDirectory::scan(dir.path()).unwrap();
        let summary = directory.summary("review").unwrap();
        let selected = directory.prepare_resume(&summary).unwrap();
        fs::write(&path, [&q1, &q2, &q3][kept - 1]).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert_eq!(Session::open(dir.path(), id()).err(), Some(Error::Stale));
        assert_eq!(
            directory.prepare_resume(&summary).unwrap().resume().err(),
            Some(Error::Stale)
        );
        assert_eq!(old, fs::read(&log).unwrap());
        let opened = selected.resume_at_inputs(&known);
        assert_eq!(bytes, fs::read(&path).unwrap());
        eprintln!(
            "Q{kept} result {:?}, {} -> {} bytes",
            opened.as_ref().err(),
            old.len(),
            fs::metadata(&log).unwrap().len()
        );
        if kept < 3 {
            assert_eq!(opened.err(), Some(Error::Stale));
            let current = fs::read(&log).unwrap();
            assert!(
                old == current,
                "lost suffix Q{kept}: history changed from {} to {} bytes",
                old.len(),
                current.len()
            );
        } else {
            let mut host = opened.unwrap();
            assert_eq!(host.since(3).unwrap()[0].action, Interrupt);
            let view = host.inputs().unwrap();
            assert_eq!(view.status("a"), Some(Committed(3)));
            assert_eq!(view.status("b"), Some(Withdrawn(3)));
        }
    }
}
fn marker_loss(remove: bool) {
    let dir = root();
    let mut s = start(dir.path());
    let r = offer("receipt", Steering);
    add(&mut s, &r);
    reply(&mut s, "answer", &[]);
    let view = s.inputs().unwrap();
    assert_eq!(s.commit_input(&view, &r), Ok(3));
    let mark = view.checkpoint();
    drop(s);
    let lock = dir.path().join("review.lock");
    if remove {
        fs::remove_file(&lock).unwrap();
    } else {
        fs::write(&lock, b"").unwrap();
    }
    let snapshot = || {
        fs::read_dir(dir.path())
            .unwrap()
            .map(|item| {
                let f = item.unwrap();
                (f.file_name(), fs::read(f.path()).unwrap())
            })
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let old = snapshot();
    let d = SessionDirectory::scan(dir.path()).unwrap();
    let item = d.summary("review").unwrap();
    assert_eq!(d.prepare_resume(&item).err(), Some(Error::Stale));
    assert_eq!(old, snapshot());
    assert_eq!(Session::open(dir.path(), id()).err(), Some(Error::Stale));
    let selectable = d.prepare_resume(&item).is_ok();
    eprintln!(
        "removed={remove} marker={:?} selectable={selectable}",
        fs::read(&lock).ok()
    );
    assert!(old == snapshot(), "refusal changed directory");
    assert!(!selectable);
    assert_eq!(take(dir.path(), &mark).err(), Some(Error::Stale));
    assert_eq!(old, snapshot());
}

#[test]
fn marker_missing_stays_missing() {
    marker_loss(true);
}
#[test]
fn marker_empty_stays_empty() {
    marker_loss(false);
}
#[test]
fn orphaned_queue_or_old_log_does_not_authorize_initialization() {
    for marker in [false, true] {
        for journal_only in [false, true] {
            let d = root();
            let mut s = open(d.path());
            let lock = d.path().join("review.lock");
            let log = d.path().join("review.json");
            let queue = d.path().join("review.inputs");
            if journal_only {
                s.create_inputs().unwrap();
            }
            drop(s);
            if marker {
                fs::write(&lock, b"").unwrap();
            } else {
                fs::remove_file(&lock).unwrap();
            }
            if journal_only {
                fs::remove_file(&log).unwrap();
            }
            // HR16: the exact published empty root may finish marking.
            if marker && !journal_only {
                let w = Session::open(d.path(), id()).unwrap();
                assert!(w.since(0).unwrap().is_empty());
                assert_eq!(fs::read(lock).unwrap(), b"1");
                continue;
            }
            let read = || [&lock, &log, &queue].map(|path| fs::read(path).ok());
            let before = read();
            assert_eq!(Session::open(d.path(), id()).err(), Some(Error::Stale));
            assert_eq!(before, read());
        }
    }
}
#[test]
fn title_does_not_hide_an_input_and_a_later_offer_cannot_change_it() {
    let d = root();
    let dir = SessionDirectory::scan(d.path()).unwrap();
    let mut writer = dir.create(id()).unwrap();
    writer.create_inputs().unwrap();
    writer.rename("name", 0, "报表").unwrap();
    begin(&mut writer);
    let later = offer("later", FollowUp);
    add(&mut writer, &later);
    reply(&mut writer, "first", &[]);
    let base = writer.inputs().unwrap();
    let first = writer.commit_input(&base, &later).unwrap();
    assert_eq!(first, 4);
    let current = writer.inputs().unwrap();
    assert!(current.checkpoint() == base.checkpoint());
    assert_eq!(base.status("later"), Some(Queued));
    assert_eq!(current.status("later"), Some(Committed(first)));
    let correction = offer("fix", Steering);
    assert_eq!(
        writer.change_inputs(&base, correction.clone()),
        Err(Error::Stale)
    );
    add(&mut writer, &correction);
    let pending = writer.inputs().unwrap();
    assert_eq!(pending.find("fix").unwrap().leaf, first);
    assert_eq!(
        writer.commit_input(&pending, &correction),
        Err(Error::State)
    );
    reply(&mut writer, "second", &[]);
    let current = writer.inputs().unwrap();
    let second = writer.commit_input(&current, &correction).unwrap();
    assert_eq!(second, 6);
    writer
        .apply(
            "finish",
            Finish {
                success: true,
                reason: "ok".into(),
            },
        )
        .unwrap();
    writer.rename("final", 7, "月报").unwrap();
    let active = writer.inputs().unwrap();
    let mark = active.checkpoint();
    drop(writer);
    let dir = SessionDirectory::scan(d.path()).unwrap();
    let item = dir.summary("review").unwrap();
    let next = dir.prepare_resume(&item).unwrap();
    let preview = next.preview_inputs(&mark).unwrap();
    let mut resumed = next.resume_at_inputs(&mark).unwrap();
    assert_eq!(resumed.title(), Some("月报"));
    let checked = resumed.inputs().unwrap();
    for view in [&active, &preview, &checked] {
        assert_eq!(view.leaf(), 8);
        let mut commits = view.committed();
        for (seq, original) in [(first, &later), (second, &correction)] {
            let (saved, record) = commits.next().unwrap();
            assert_eq!(saved, seq);
            assert!(record.request == *original);
            assert_eq!(view.status(&original.id), Some(Committed(seq)));
        }
        assert!(commits.next().is_none());
    }
    for stale in [&preview, &active] {
        assert_eq!(resumed.commit_input(stale, &later), Err(Error::Stale));
    }
    assert_eq!(
        resumed.change_inputs(&checked, withdraw("fix")),
        Err(Error::State)
    );
    assert!(resumed.since(8).unwrap().is_empty());
}

#[test]
fn commit_matches_operator_and_identity_even_when_the_text_is_identical() {
    let dir = root();
    let mut writer = start(dir.path());
    let first = offer("first", Steering);
    let mut next = first.clone();
    next.id = "second".into();
    next.operator = "second-person".into();
    add(&mut writer, &first);
    add(&mut writer, &next);
    reply(&mut writer, "ready", &[]);
    let ready = writer.inputs().unwrap();
    let mut mismatch = first.clone();
    mismatch.operator = next.operator.clone();
    assert_eq!(writer.commit_input(&ready, &mismatch), Err(Error::Conflict));
    assert_eq!(writer.commit_input(&ready, &next), Err(Error::State));
    let seq = writer.commit_input(&ready, &first).unwrap();
    let now = writer.inputs().unwrap();
    assert_eq!(now.status(&first.id), Some(Committed(seq)));
    assert_eq!(now.status(&next.id), Some(Queued));
    assert!(now.next(Steering).unwrap().request == next);
    let history = writer.since(0).unwrap().to_vec();
    assert!(matches!(&history.last().unwrap().action,Input(i) if i.lane()==Steering));
    drop(writer);
    let mut writer = take(dir.path(), &now.checkpoint()).unwrap();
    let recovered = writer.inputs().unwrap();
    assert!(recovered.checkpoint() == now.checkpoint());
    assert_eq!(recovered.status(&next.id), Some(Held));
    assert_eq!(recovered.status(&first.id), Some(Committed(seq)));
    let mut all = recovered.committed();
    let (stored, record) = all.next().unwrap();
    assert_eq!(stored, seq);
    assert!(record.request == first);
    assert!(all.next().is_none());
    assert_eq!(writer.since(0).unwrap()[..history.len()], history);
}

#[test]
fn takeover_keeps_the_checked_queue_until_the_first_read() {
    let dir = root();
    let mut writer = start(dir.path());
    let request = offer("first", Steering);
    add(&mut writer, &request);
    reply(&mut writer, "ok", &[]);
    let before = writer.inputs().unwrap();
    writer.commit_input(&before, &request).unwrap();
    let queue = dir.path().join("review.inputs");
    let prefix = fs::read(&queue).unwrap();
    add(&mut writer, &offer("other", FollowUp));
    add(&mut writer, &withdraw("other"));
    let confirmed = fs::read(&queue).unwrap();
    let mark = writer.inputs().unwrap().checkpoint();
    drop(writer);
    let mut resumed = take(dir.path(), &mark).unwrap();
    let log = dir.path().join("review.json");
    let saved = fs::read(&log).unwrap();
    fs::write(&queue, &prefix).unwrap();
    assert_eq!(resumed.inputs().err(), Some(Error::Stale));
    assert_eq!(fs::read(log).unwrap(), saved);
    assert_eq!(fs::read(&queue).unwrap(), prefix);
    fs::write(&queue, confirmed).unwrap();
    let v = resumed.inputs().unwrap();
    assert!(v.checkpoint() == mark);
    assert_eq!(v.status("other"), Some(Withdrawn(3)));
    assert_eq!(v.status("first"), Some(Committed(3)));
}

#[test]
fn eligibility_precedes_capacity_and_both_preserve_the_original_request() {
    for eligible in [false, true] {
        let d = root();
        let mut s = start(d.path());
        let correction = offer("amend", Steering);
        add(&mut s, &correction);
        let large = "x".repeat(28 * 1024 * 1024);
        let refused = if eligible {
            reply(&mut s, "ready", &[]);
            Assistant {
                text: large,
                calls: vec![],
            }
        } else {
            reply(&mut s, "waiting", &["read"]);
            let view = s.inputs().unwrap();
            assert_eq!(s.commit_input(&view, &correction), Err(Error::State));
            Observe {
                call: "read".into(),
                content: large,
                failed: false,
            }
        };
        let saved =
            || ["review.json", "review.inputs"].map(|name| fs::read(d.path().join(name)).unwrap());
        let history = s.since(0).unwrap().to_vec();
        let before = saved();
        assert_eq!(s.apply("too-big", refused), Err(Error::Capacity));
        let view = s.inputs().unwrap();
        let why = if eligible {
            Error::Capacity
        } else {
            Error::State
        };
        assert_eq!(s.commit_input(&view, &correction), Err(why));
        assert_eq!(s.since(0).unwrap(), history);
        assert_eq!(before, saved());
        let after = s.inputs().unwrap();
        assert!(after.checkpoint() == view.checkpoint());
        assert!(after.next(Steering).unwrap().request == correction);
        assert_eq!(after.status(&correction.id), Some(Queued));
        assert_eq!(s.state(), &State::Running);
        if !eligible {
            assert_eq!(
                s.apply(
                    "finish",
                    Finish {
                        success: true,
                        reason: "incomplete".into()
                    }
                ),
                Err(Error::State)
            );
        }
        s.apply("stop", Interrupt).unwrap();
        assert_eq!(s.inputs().unwrap().status(&correction.id), Some(Held));
    }
}

#[test]
fn refusing_the_last_tool_opens_only_the_steering_boundary() {
    for lane in [Steering, FollowUp] {
        let d = root();
        let mut s = start(d.path());
        let req = offer("offer", lane);
        add(&mut s, &req);
        reply(&mut s, "tools", &["first", "last"]);
        for call in ["first", "last"] {
            let n = s
                .apply(
                    call,
                    Propose {
                        call: call.into(),
                        version: "v".into(),
                        summary: "write".into(),
                        expires: 10,
                    },
                )
                .unwrap()
                .sequence;
            s.apply(
                &format!("deny-{n}"),
                Decide {
                    proposal: n,
                    approve: false,
                    version: "v".into(),
                    now: 1,
                },
            )
            .unwrap();
            let view = s.inputs().unwrap();
            let result = s.commit_input(&view, &req);
            if call == "last" && lane == Steering {
                assert_eq!(result, Ok(7));
            } else {
                assert_eq!(result, Err(Error::State));
            }
        }
        let mark = s.inputs().unwrap().checkpoint();
        drop(s);
        let mut resumed = take(d.path(), &mark).unwrap();
        let view = resumed.inputs().unwrap();
        assert!(view.checkpoint() == mark);
        let expected = if lane == Steering { Committed(7) } else { Held };
        assert_eq!(view.status("offer"), Some(expected));
        assert_eq!(resumed.state(), &State::Idle);
    }
}
