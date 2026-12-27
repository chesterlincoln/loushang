use loushang::harness::continuation::{
    Accepted, Access, Admission, Head, Intent, Proof, commit, lookup, preview,
};
use loushang::harness::{
    Action, Binding, Error, Session, SessionDirectory, State,
    inputs::{Change, Lane, Request},
};
use std::{
    cell::Cell,
    fs::{self, File},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
};
use tempfile::TempDir;

fn home() -> TempDir {
    let root = tempfile::tempdir().unwrap();
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).unwrap();
    root
}
fn binding() -> Binding {
    Binding {
        session: "s".into(),
        product: "notes".into(),
        workspace: "west".into(),
        model: "old".into(),
    }
}
fn originals(root: &Path) -> Vec<(String, Vec<u8>, u64)> {
    let mut files: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|p| {
            let p = p.unwrap().path();
            (
                p.file_name().unwrap().to_str().unwrap().to_owned(),
                fs::read(&p).unwrap(),
                fs::metadata(&p).unwrap().ino(),
            )
        })
        .collect();
    files.sort();
    files
}

#[test]
fn first_message_without_completion_marker_is_never_repaired_by_open() {
    let root = home();
    let path = root.path();
    let writer = SessionDirectory::scan(path)
        .unwrap()
        .create_first(&binding(), "original", "已发表")
        .unwrap();
    drop(writer);
    fs::write(path.join("s.lock"), []).unwrap();
    let before = originals(path);
    assert_eq!(Session::open(path, binding()).err(), Some(Error::Stale));
    assert_eq!(originals(path), before);
}

struct Desk {
    root: TempDir,
    registered: File,
    revoke_on_lookup: bool,
    intent: Intent,
    saved: Option<Proof>,
    readable: Cell<bool>,
    owner: u64,
    settled: bool,
    checks: Cell<usize>,
    revoke: usize,
}

impl Access for Desk {
    fn readable(&self) -> bool {
        self.readable.get()
    }
    fn confirm(&self, head: &Head, opened: &File) -> bool {
        let root = self.registered.metadata().unwrap();
        let file = opened.metadata().unwrap();
        head.source == "registered"
            && head.binding == binding()
            && (file.dev(), file.ino()) == (root.dev(), root.ino())
    }
    fn authorized(&self, request: &Intent) -> bool {
        let n = self.checks.get() + 1;
        self.checks.set(n);
        if self.revoke == n {
            self.readable.set(false);
        }
        self.readable()
            && self.settled
            && self.owner == request.base.writer
            && request == &self.intent
    }
    fn receipt(&self, op: &str) -> Option<&Proof> {
        if self.revoke_on_lookup {
            self.readable.set(false);
        }
        self.saved.as_ref().filter(|proof| proof.intent.id == op)
    }
}

fn fresh(path: &Path, host: &Desk) -> Box<Accepted> {
    let Admission::New(live) = commit(path, host, &host.intent).unwrap() else {
        panic!("重复写权")
    };
    live
}

fn setup(queue: bool) -> (Desk, Session) {
    let root = home();
    let mut writer = SessionDirectory::scan(root.path())
        .unwrap()
        .create(binding())
        .unwrap();
    let inputs = queue.then(|| writer.create_inputs().unwrap().checkpoint());
    writer
        .apply(
            "user/start",
            Action::Begin {
                prompt: "原始问题".into(),
            },
        )
        .unwrap();
    writer.apply("done", Action::Interrupt).unwrap();
    let view = Session::inspect(root.path(), &binding()).unwrap().unwrap();
    let base = Head {
        source: "registered".into(),
        binding: binding(),
        history: view.history_checkpoint(2).unwrap(),
        inputs,
        writer: 7,
    };
    let intent = Intent {
        base,
        id: "send-9".into(),
        next: 11,
        choice: "Gold".into(),
        text: " 继续 ".into(),
    };
    (
        Desk {
            registered: File::open(root.path()).unwrap(),
            revoke_on_lookup: false,
            root,
            intent,
            saved: None,
            readable: Cell::new(true),
            owner: 7,
            settled: true,
            checks: Cell::new(0),
            revoke: 0,
        },
        writer,
    )
}

#[test]
fn preview_never_interrupts_a_live_writer_or_licenses_the_old_owner() {
    let (mut host, mut writer) = setup(true);
    writer
        .apply(
            "next",
            Action::Begin {
                prompt: "unsettled".into(),
            },
        )
        .unwrap();
    let path = host.root.path();
    host.intent.base.history = Session::inspect(path, &binding())
        .unwrap()
        .unwrap()
        .history_checkpoint(3)
        .unwrap();
    let before = originals(path);
    assert_eq!(preview(path, &host, &host.intent.base), Ok(State::Running));
    drop(writer);
    assert_eq!(commit(path, &host, &host.intent).err(), Some(Error::State));
    assert_eq!(originals(path), before);
}

#[test]
fn lost_reply_is_only_evidence_of_one_admitted_turn() {
    for queue in [false, true] {
        let (mut host, writer) = setup(queue);
        let path = host.root.path();
        assert_eq!(commit(path, &host, &host.intent).err(), Some(Error::Busy));
        drop(writer);
        let live = fresh(path, &host);
        assert_eq!(live.session().state(), &State::Running);
        assert_eq!(live.session().binding(), &binding());
        let suffix = live.session().since(2).unwrap();
        assert_eq!(suffix.len(), 1);
        assert_eq!(
            suffix[0].action,
            Action::Begin {
                prompt: " 继续 ".into()
            }
        );
        let before = originals(path);
        assert_eq!(lookup(path, &host, "send-9"), Err(Error::Stale));
        host.saved = Some(live.proof().clone());
        drop(live);
        host.owner = 11;
        host.settled = false;
        assert_eq!(lookup(path, &host, "send-9"), Ok(3));
        assert!(matches!(
            commit(path, &host, &host.intent),
            Ok(Admission::Existing(3))
        ));
        let mut changed = host.intent.clone();
        changed.text = "继续".into();
        assert_eq!(commit(path, &host, &changed).err(), Some(Error::Conflict));
        host.saved.as_mut().unwrap().intent.choice = "Blue".into();
        assert_eq!(lookup(path, &host, "send-9"), Err(Error::Conflict));
        host.readable.set(false);
        assert_eq!(lookup(path, &host, "send-9"), Err(Error::Denied));
        assert_eq!(lookup(path, &host, "missing"), Err(Error::Denied));
        assert_eq!(originals(path), before);
    }
}

#[test]
fn stale_writer_unsettled_effect_changed_choice_and_mid_commit_revocation() {
    let (mut host, writer) = setup(true);
    drop(writer);
    let path = host.root.path();
    let before = originals(path);
    let send = |h: &Desk| commit(path, h, &h.intent).err();
    host.owner = 8;
    assert_eq!(send(&host), Some(Error::Denied));
    host.owner = 7;
    host.settled = false;
    assert_eq!(send(&host), Some(Error::Denied));
    host.settled = true;
    let mut forged = host.intent.clone();
    forged.choice = "other".into();
    assert_eq!(commit(path, &host, &forged).err(), Some(Error::Denied));
    host.checks.set(0);
    host.revoke = 2;
    assert_eq!(send(&host), Some(Error::Denied));
    assert_eq!(originals(path), before);
}

#[test]
fn queue_rollback_tail_and_unexpected_queue_all_block() {
    let (mut host, mut writer) = setup(true);
    let path = host.root.path();
    let old = fs::read(path.join("s.inputs")).unwrap();
    writer
        .apply(
            "active",
            Action::Begin {
                prompt: "more".into(),
            },
        )
        .unwrap();
    enqueue(&mut writer);
    let current = writer.inputs().unwrap().checkpoint();
    writer.apply("stop", Action::Interrupt).unwrap();
    host.intent.base.history = Session::inspect(path, &binding())
        .unwrap()
        .unwrap()
        .history_checkpoint(4)
        .unwrap();
    drop(writer);
    let before = originals(path);
    assert_eq!(preview(path, &host, &host.intent.base), Err(Error::Stale));
    host.intent.base.inputs = None;
    assert_eq!(commit(path, &host, &host.intent).err(), Some(Error::Stale));
    assert_eq!(originals(path), before);
    host.intent.base.inputs = Some(current);
    fs::write(path.join("s.inputs"), old).unwrap();
    let before = originals(path);
    assert_eq!(commit(path, &host, &host.intent).err(), Some(Error::Stale));
    assert_eq!(originals(path), before);
}

#[test]
fn same_name_elsewhere_and_main_history_rollback_cannot_append() {
    let (mut host, writer) = setup(false);
    drop(writer);
    let path = host.root.path();
    let copy = home();
    for name in ["s.json", "s.lock"] {
        fs::copy(path.join(name), copy.path().join(name)).unwrap();
    }
    let duplicate = originals(copy.path());
    assert!(commit(copy.path(), &host, &host.intent).is_err());
    assert_eq!(originals(copy.path()), duplicate);
    let accepted = fresh(path, &host);
    let proof = accepted.proof().clone();
    drop(accepted);
    host.saved = Some(proof.clone());
    host.intent.base.history = proof.history;
    host.intent.id = "send-10".into();
    // 同一根、格式和旧绑定均有效，但少了刚才已确认的一条。
    fs::copy(copy.path().join("s.json"), path.join("s.json")).unwrap();
    let before = originals(path);
    assert_eq!(lookup(path, &host, "send-9"), Err(Error::Stale));
    assert_eq!(commit(path, &host, &host.intent).err(), Some(Error::Stale));
    assert_eq!(originals(path), before);
}

fn enqueue(writer: &mut Session) {
    let base = writer.inputs().unwrap();
    writer
        .change_inputs(
            &base,
            Request {
                id: "q1".into(),
                operator: "alice".into(),
                change: Change::Submit {
                    lane: Lane::FollowUp,
                    text: "另件".into(),
                    configuration: "old".into(),
                },
            },
        )
        .unwrap();
}

#[test]
fn later_queue_growth_does_not_erase_a_confirmed_input() {
    let (mut host, writer) = setup(true);
    drop(writer);
    let path = host.root.path();
    let accepted = fresh(path, &host);
    host.saved = Some(accepted.proof().clone());
    drop(accepted);
    let dir = SessionDirectory::scan(path).unwrap();
    let selection = dir.prepare_resume(&dir.summary("s").unwrap()).unwrap();
    let mut writer = selection
        .resume_at_inputs(host.intent.base.inputs.as_ref().unwrap())
        .unwrap();
    writer
        .apply(
            "other",
            Action::Begin {
                prompt: "later".into(),
            },
        )
        .unwrap();
    enqueue(&mut writer);
    drop(writer);
    let before = originals(path);
    assert_eq!(lookup(path, &host, "send-9"), Ok(3));
    assert_eq!(originals(path), before);
}

#[test]
fn invalid_intent_and_nonadvancing_writer_leave_no_trace() {
    let (host, writer) = setup(false);
    drop(writer);
    let path = host.root.path();
    let before = originals(path);
    for (id, choice, text, next) in [
        ("", "x", "hi", 8),
        ("x", "a/b", "hi", 8),
        ("x", "x", " ", 8),
        ("x", "x", "hi", 7),
        ("x", "x", "hi", 6),
        ("x", "x", &"文".repeat(5462), 8),
    ] {
        let invalid = Intent {
            base: host.intent.base.clone(),
            id: id.into(),
            choice: choice.into(),
            text: text.into(),
            next,
        };
        assert_eq!(commit(path, &host, &invalid).err(), Some(Error::Invalid));
    }
    assert_eq!(originals(path), before);
}

#[test]
fn legacy_same_id_cannot_be_reallocated_with_another_choice() {
    let (mut host, mut writer) = setup(false);
    let id = "resume/1/send-9/4/5/Blue";
    writer
        .apply(
            id,
            Action::Begin {
                prompt: "other".into(),
            },
        )
        .unwrap();
    writer.apply("stop", Action::Interrupt).unwrap();
    drop(writer);
    let path = host.root.path();
    host.intent.base.history = Session::inspect(path, &binding())
        .unwrap()
        .unwrap()
        .history_checkpoint(4)
        .unwrap();
    let before = originals(path);
    assert_eq!(
        commit(path, &host, &host.intent).err(),
        Some(Error::Conflict)
    );
    assert_eq!(lookup(path, &host, "send-9"), Err(Error::Stale));
    assert_eq!(originals(path), before);
}

#[test]
fn same_path_copy_does_not_inherit_registration() {
    let (host, writer) = setup(false);
    drop(writer);
    let path = host.root.path();
    let prior = home();
    fs::rename(path, prior.path().join("original")).unwrap();
    fs::create_dir(path).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    for name in ["s.json", "s.lock"] {
        fs::copy(prior.path().join("original").join(name), path.join(name)).unwrap();
    }
    let before = originals(path);
    assert!(commit(path, &host, &host.intent).is_err());
    assert_eq!(originals(path), before);
}

#[test]
fn withdrawal_during_receipt_lookup_masks_success_and_failure() {
    let (mut host, writer) = setup(false);
    drop(writer);
    let path = host.root.path();
    host.saved = Some(fresh(path, &host).proof().clone());
    host.revoke_on_lookup = true;
    let before = originals(path);
    for op in ["send-9", "unknown"] {
        host.readable.set(true);
        assert_eq!(lookup(path, &host, op), Err(Error::Denied));
    }
    assert_eq!(originals(path), before);
}

#[test]
fn exact_text_and_reference_bounds_survive_the_same_commit() {
    let (mut host, writer) = setup(false);
    drop(writer);
    host.intent.text = "a".repeat(16384);
    host.intent.id = "o".repeat(80);
    host.intent.choice = "r".repeat(80);
    host.intent.next = u64::MAX;
    let path = host.root.path();
    host.saved = Some(fresh(path, &host).proof().clone());
    assert_eq!(lookup(path, &host, &host.intent.id), Ok(3));
}
