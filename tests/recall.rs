use loushang::harness::{
    Action, Binding, Entry, Error, Session, SessionDirectory, State,
    discovery::{self, Access, Grant, Issue, Visibility},
    inputs::{Change, Lane, Request},
};
use loushang::hosting::{StateLease, WorkspaceRoots};
use std::{
    fs::{self, File},
    os::unix::fs::PermissionsExt,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
fn home() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}
fn binding(project: &str, id: &str) -> Binding {
    Binding {
        product: "coding".into(),
        workspace: project.into(),
        session: id.into(),
        model: "saved".into(),
    }
}
fn begin(dir: &Path, project: &str, id: &str, text: &str) -> Session {
    let mut s = SessionDirectory::scan(dir)
        .unwrap()
        .create(binding(project, id))
        .unwrap();
    s.rename("title", 0, "月报").unwrap();
    s.apply(
        "start",
        Action::Begin {
            prompt: text.into(),
        },
    )
    .unwrap();
    s
}
struct Reader {
    grant: Grant,
    lease: StateLease,
    see: Visibility,
    stop: Arc<AtomicBool>,
    on_row: Option<Box<dyn Fn() + Send>>,
}
impl Reader {
    fn new(roots: &WorkspaceRoots, id: &str) -> Self {
        Self {
            grant: Grant {
                product: "coding".into(),
                project: id.into(),
                source: format!("dir-{id}"),
                viewer: "owner".into(),
                target: "monthly".into(),
                generation: 1,
            },
            lease: roots.state_dir().unwrap(),
            see: Visibility::Inputs,
            stop: Arc::new(AtomicBool::new(false)),
            on_row: None,
        }
    }
}
impl Access for Reader {
    fn current(&self) -> Option<&Grant> {
        Some(&self.grant)
    }
    fn confirm(&self, file: &File) -> bool {
        self.lease.confirm(file).is_ok()
    }
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
    fn visibility(&self, b: &Binding) -> Visibility {
        if let Some(f) = &self.on_row {
            f();
        }
        if b.session == "hidden" {
            Visibility::Hidden
        } else {
            self.see
        }
    }
    fn include(&self, _: &Binding, entry: &Entry, submitted: Option<&Request>) -> Option<bool> {
        match entry.op.as_str() {
            "unverified" => None,
            "private" => Some(false),
            "start" => Some(submitted.is_none()),
            _ => Some(submitted.is_some_and(|r| r.operator == "owner")),
        }
    }
}
fn image(path: &Path) -> std::collections::BTreeMap<std::ffi::OsString, Vec<u8>> {
    fs::read_dir(path)
        .unwrap()
        .map(|e| {
            let f = e.unwrap();
            (f.file_name(), fs::read(f.path()).unwrap())
        })
        .collect()
}

#[test]
fn one_corrupt_log_blocks_the_entire_source_not_its_neighbor() {
    let project = home();
    let east = home();
    let west = home();
    let roots = WorkspaceRoots::open(project.path(), east.path(), &[]).unwrap();
    let e = Reader::new(&roots, "east");
    let _running = begin(east.path(), "east", "a", "东");
    let _other = begin(east.path(), "east", "b", "损坏前");
    let broken = east.path().join("b.json");
    let saved = fs::read(&broken).unwrap();
    fs::write(&broken, b"{").unwrap();
    let raw = SessionDirectory::scan(east.path()).unwrap();
    assert_eq!(
        raw.ids()
            .iter()
            .filter_map(|id| raw.summary(id).ok())
            .count(),
        1
    );
    let before = image(east.path());
    let partial = discovery::list(east.path(), &e.grant, &e).unwrap();
    assert_eq!(partial.gaps(), &[Error::Corrupt]);
    let a = &partial.rows()[0];
    assert_eq!(a.title(), Some("月报"));
    assert!(!a.readable());
    assert_eq!(image(east.path()), before);
    let west_project = home();
    let other = WorkspaceRoots::open(west_project.path(), west.path(), &[]).unwrap();
    let w = Reader::new(&other, "west");
    let _west = begin(west.path(), "west", "a", "西");
    let west_rows = discovery::list(west.path(), &w.grant, &w).unwrap();
    let b = &west_rows.rows()[0];
    assert_eq!(a.id(), b.id());
    assert_eq!(a.title(), b.title());
    assert_eq!(b.grant().project, "west");
    assert_eq!(
        a.preview(west.path(), &w, "a", None).err(),
        Some(Issue::Session(Error::Denied))
    );
    assert_eq!(
        b.preview(west.path(), &w, "a", None)
            .unwrap()
            .inputs()
            .next_back(),
        Some((2, "西"))
    );
    fs::write(broken, saved).unwrap();
    assert_eq!(
        a.preview(east.path(), &e, "a", None).err(),
        Some(Issue::Incomplete)
    );
    let clean = discovery::list(east.path(), &e.grant, &e).unwrap();
    assert!(clean.gaps().is_empty());
    assert_eq!(clean.rows().len(), 2);
    let selected = &clean.rows()[0];
    assert_eq!(
        selected
            .preview(east.path(), &e, "a", None)
            .unwrap()
            .inputs()
            .next(),
        Some((2, "东"))
    );
    drop(e);
    assert!(roots.try_release().is_ok());
}

#[test]
fn exact_log_and_queue_heads_are_both_required() {
    let project = home();
    let dir = home();
    let d = dir.path();
    let roots = WorkspaceRoots::open(project.path(), d, &[]).unwrap();
    let reader = Reader::new(&roots, "east");
    let mut writer = SessionDirectory::scan(d)
        .unwrap()
        .create(binding("east", "a"))
        .unwrap();
    let old = writer.create_inputs().unwrap().checkpoint();
    writer
        .apply(
            "start",
            Action::Begin {
                prompt: "原文".into(),
            },
        )
        .unwrap();
    let submit = |id: &str, lane: Lane, text: &str| Request {
        id: id.into(),
        operator: "owner".into(),
        change: Change::Submit {
            lane,
            text: text.into(),
            configuration: "active".into(),
        },
    };
    let later = submit("1", Lane::FollowUp, "未收录");
    let correction = submit("9", Lane::Steering, "原文");
    for req in [&later, &correction] {
        let view = writer.inputs().unwrap();
        writer.change_inputs(&view, req.clone()).unwrap();
    }
    writer
        .apply(
            "answer",
            Action::Assistant {
                text: "私有".into(),
                calls: vec![],
            },
        )
        .unwrap();
    let view = writer.inputs().unwrap();
    let mark = view.checkpoint();
    writer.commit_input(&view, &correction).unwrap();
    let listed = discovery::list(d, &reader.grant, &reader).unwrap();
    let row = &listed.rows()[0];
    let before = image(d);
    assert_eq!(
        row.preview(d, &reader, "a", None).err(),
        Some(Issue::Incomplete)
    );
    assert_eq!(
        row.preview(d, &reader, "a", Some(&old)).err(),
        Some(Issue::Session(Error::Stale))
    );
    for _ in 0..2 {
        let p = row.preview(d, &reader, "a", Some(&mark)).unwrap();
        assert_eq!(
            p.inputs().rev().collect::<Vec<_>>(),
            [(3, "原文"), (1, "原文")]
        );
    }
    assert_eq!(image(d), before);
    assert_eq!(writer.state(), &State::Running);
    assert!(writer.inputs().unwrap().checkpoint() == mark);
    drop(writer);
    fs::remove_file(d.join("a.inputs")).unwrap();
    assert_eq!(
        row.preview(d, &reader, "a", Some(&mark)).err(),
        Some(Issue::Session(Error::Stale))
    );
    assert!(!d.join("a.inputs").exists());
}

#[test]
fn old_row_cannot_survive_a_switch_or_a_same_revision_replacement() {
    let project = home();
    let dir = home();
    let d = dir.path();
    let roots = WorkspaceRoots::open(project.path(), d, &[]).unwrap();
    let mut reader = Reader::new(&roots, "east");
    drop(begin(d, "east", "a", "甲"));
    drop(begin(d, "east", "hidden", "乙"));
    drop(begin(d, "west", "other", "丙"));
    let listed = discovery::list(d, &reader.grant, &reader).unwrap();
    assert_eq!(listed.rows().len(), 1);
    let row = &listed.rows()[0];
    assert!(row.readable());
    assert_eq!(
        row.preview(d, &reader, "hidden", None).err(),
        Some(Issue::Session(Error::Stale))
    );
    reader.see = Visibility::Hidden;
    assert!(
        discovery::list(d, &reader.grant, &reader)
            .unwrap()
            .rows()
            .is_empty()
    );
    assert_eq!(
        row.preview(d, &reader, "a", None).err(),
        Some(Issue::Session(Error::Denied))
    );
    reader.see = Visibility::TitleOnly;
    let titles = discovery::list(d, &reader.grant, &reader).unwrap();
    assert!(!titles.rows()[0].readable());
    assert_eq!(
        row.preview(d, &reader, "a", None).err(),
        Some(Issue::Session(Error::Denied))
    );
    reader.see = Visibility::Inputs;
    assert_eq!(
        titles.rows()[0].preview(d, &reader, "a", None).err(),
        Some(Issue::Session(Error::Denied))
    );
    let alias = d.join("alias.json");
    fs::copy(d.join("a.json"), &alias).unwrap();
    assert_eq!(
        row.preview(d, &reader, "a", None).err(),
        Some(Issue::Incomplete)
    );
    fs::remove_file(alias).unwrap();
    let other = home();
    drop(begin(other.path(), "east", "a", "丁"));
    fs::copy(other.path().join("a.json"), d.join("a.json")).unwrap();
    assert_eq!(
        row.preview(d, &reader, "a", None).err(),
        Some(Issue::Session(Error::Stale))
    );
    let new = discovery::list(d, &reader.grant, &reader).unwrap();
    let fresh = &new.rows()[0];
    assert_eq!(
        fresh
            .preview(d, &reader, "a", None)
            .unwrap()
            .inputs()
            .next(),
        Some((2, "丁"))
    );
    for change in [0, 1, 2, 3, 4, 5] {
        reader.grant = fresh.grant().clone();
        match change {
            0 => reader.grant.project.push('x'),
            1 => reader.grant.viewer.push('x'),
            2 => reader.grant.product.push('x'),
            3 => reader.grant.source.push('x'),
            4 => reader.grant.target.push('x'),
            _ => reader.grant.generation += 2,
        }
        let missing = d.join("missing");
        assert_eq!(
            discovery::list(&missing, fresh.grant(), &reader).err(),
            Some(Issue::Session(Error::Denied))
        );
        assert_eq!(
            fresh.preview(d, &reader, "a", None).err(),
            Some(Issue::Session(Error::Denied))
        );
    }
}

#[test]
fn reject_an_unverified_input_instead_of_returning_a_prefix() {
    let project = home();
    let dir = home();
    let d = dir.path();
    let roots = WorkspaceRoots::open(project.path(), d, &[]).unwrap();
    let reader = Reader::new(&roots, "east");
    let mut session = begin(d, "east", "a", "公开");
    for op in ["private", "unverified"] {
        session
            .apply(&format!("end-{op}"), Action::Interrupt)
            .unwrap();
        session
            .apply(
                op,
                Action::Begin {
                    prompt: "保留".into(),
                },
            )
            .unwrap();
        let listed = discovery::list(d, &reader.grant, &reader).unwrap();
        let result = listed.rows()[0].preview(d, &reader, "a", None);
        if op == "private" {
            assert_eq!(result.unwrap().inputs().collect::<Vec<_>>(), [(2, "公开")]);
        } else {
            assert_eq!(result.err(), Some(Issue::Incomplete));
        }
    }
}

#[test]
fn count_failed_bytes_and_limit_candidates_before_filtering() {
    let project = home();
    let dir = home();
    let d = dir.path();
    let roots = WorkspaceRoots::open(project.path(), d, &[]).unwrap();
    let reader = Reader::new(&roots, "east");
    drop(begin(d, "east", "a", "公开"));
    let poison = d.join("b.json");
    fs::copy(d.join("a.json"), &poison).unwrap();
    let list = discovery::list(d, &reader.grant, &reader).unwrap();
    assert_eq!(list.gaps(), &[Error::Binding]);
    assert!(!list.rows()[0].readable());
    let size = fs::metadata(d.join("a.json")).unwrap().len();
    File::create(&poison)
        .unwrap()
        .set_len(32 * 1024 * 1024 - size)
        .unwrap();
    drop(begin(d, "west", "c", "不计入结果"));
    assert_eq!(
        discovery::list(d, &reader.grant, &reader).unwrap().gaps(),
        &[Error::Corrupt, Error::Capacity]
    );
    File::create(&poison)
        .unwrap()
        .set_len(32 * 1024 * 1024 - size + 1)
        .unwrap();
    assert_eq!(
        discovery::list(d, &reader.grant, &reader).unwrap().gaps(),
        &[Error::Capacity]
    );
    fs::remove_file(poison).unwrap();
    let raw = SessionDirectory::scan(d).unwrap();
    for i in 0..254 {
        raw.create(binding("west", &format!("x{i}"))).unwrap();
    }
    assert!(
        discovery::list(d, &reader.grant, &reader)
            .unwrap()
            .gaps()
            .is_empty()
    );
    raw.create(binding("west", "zz")).unwrap();
    let list = discovery::list(d, &reader.grant, &reader).unwrap();
    assert_eq!(list.gaps(), &[Error::Capacity]);
    assert!(!list.rows()[0].readable());
}

#[test]
fn retired_neighbor_needs_a_verified_receipt() {
    let project = home();
    let dir = home();
    let d = dir.path();
    let roots = WorkspaceRoots::open(project.path(), d, &[]).unwrap();
    let reader = Reader::new(&roots, "east");
    SessionDirectory::scan(d)
        .unwrap()
        .create(binding("east", "old"))
        .unwrap();
    let found = SessionDirectory::scan(d).unwrap();
    let item = found.summary("old").unwrap();
    found.retire(&item, "retiring", None).unwrap();
    let empty = discovery::list(d, &reader.grant, &reader).unwrap();
    assert!(empty.gaps().is_empty() && empty.rows().is_empty());
    let file = d.join("old.json");
    let saved = fs::read_to_string(&file).unwrap();
    fs::write(&file, saved.replace("retiring", "tampered")).unwrap();
    assert_eq!(
        discovery::list(d, &reader.grant, &reader).unwrap().gaps(),
        &[Error::Corrupt]
    );
}

#[test]
fn stop_revocation_and_root_replacement_prevent_publication() {
    let project = home();
    let dir = home();
    let d = dir.path();
    let roots = WorkspaceRoots::open(project.path(), d, &[]).unwrap();
    let mut reader = Reader::new(&roots, "east");
    drop(begin(d, "east", "a", "公开"));
    reader.stop.store(true, Ordering::Release);
    assert_eq!(
        discovery::list(d, &reader.grant, &reader).err(),
        Some(Issue::Cancelled)
    );
    reader.stop.store(false, Ordering::Release);
    let held = roots.clone();
    reader.on_row = Some(Box::new(move || held.revoke()));
    assert_eq!(
        discovery::list(d, &reader.grant, &reader).err(),
        Some(Issue::Session(Error::Denied))
    );
    drop(reader);
    assert!(roots.try_release().is_ok());

    let roots = WorkspaceRoots::open(project.path(), d, &[]).unwrap();
    let mut reader = Reader::new(&roots, "east");
    let old = home();
    let path = d.to_path_buf();
    let moved = old.path().join("old");
    reader.on_row = Some(Box::new(move || {
        fs::rename(&path, &moved).unwrap();
        fs::create_dir(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    }));
    assert_eq!(
        discovery::list(d, &reader.grant, &reader).err(),
        Some(Issue::Session(Error::Stale))
    );
    assert!(image(d).is_empty());
    fs::remove_dir(d).unwrap();
    fs::rename(old.path().join("old"), d).unwrap();
    assert!(
        roots.verify().is_err(),
        "restoring a moved root must not restore its authorization"
    );
}

#[test]
fn a_cancelled_worker_keeps_its_lease_until_exit() {
    use std::{sync::mpsc::channel, time::Duration};
    let project = home();
    let dir = home();
    let d = dir.path();
    let roots = WorkspaceRoots::open(project.path(), d, &[]).unwrap();
    let mut reader = Reader::new(&roots, "east");
    drop(begin(d, "east", "a", "公开"));
    let (entered, wait) = channel();
    let (go, pause) = channel();
    let stop = reader.stop.clone();
    reader.on_row = Some(Box::new(move || {
        entered.send(()).unwrap();
        pause.recv_timeout(Duration::from_secs(10)).unwrap();
    }));
    let path = d.to_path_buf();
    let worker = std::thread::spawn(move || discovery::list(&path, &reader.grant, &reader).err());
    wait.recv_timeout(Duration::from_secs(10)).unwrap();
    stop.store(true, Ordering::Release);
    let (error, owner) = roots.try_release().err().unwrap();
    assert_eq!(error, loushang::hosting::Error::Busy);
    go.send(()).unwrap();
    assert_eq!(worker.join().unwrap(), Some(Issue::Cancelled));
    assert!(owner.try_release().is_ok());
}

#[test]
fn exceeding_the_deadline_never_publishes_results() {
    let project = home();
    let dir = home();
    let d = dir.path();
    let roots = WorkspaceRoots::open(project.path(), d, &[]).unwrap();
    let mut reader = Reader::new(&roots, "east");
    drop(begin(d, "east", "a", "公开"));
    reader.on_row = Some(Box::new(|| {
        std::thread::sleep(std::time::Duration::from_secs(5))
    }));
    assert_eq!(
        discovery::list(d, &reader.grant, &reader).err(),
        Some(Issue::TimedOut)
    );
    drop(reader);
    assert!(roots.try_release().is_ok());
}
