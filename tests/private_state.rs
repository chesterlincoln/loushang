use loushang::hosting::{
    Cancellation, Command, Effect, Error, Grant, Operation, WorkspaceRoots, create,
    discovery::Query, git,
};
use std::{
    fs::{self, Permissions},
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    path::{Path, PathBuf},
    time::Duration,
};

const MARKER: &str = "private-session-contents";
const FILE: &str = "state/old.json";

fn grant(path: &str, writable: bool) -> Vec<Grant> {
    vec![Grant {
        path: path.to_owned(),
        writable,
    }]
}

fn cmd() -> Command {
    Command {
        argv: vec!["/usr/bin/cat".into(), FILE.into()],
        timeout: Duration::from_secs(2),
    }
}

fn private_dir(p: &Path) {
    fs::create_dir(p).unwrap();
    fs::set_permissions(p, Permissions::from_mode(0o700)).unwrap();
}

struct Site {
    temp: tempfile::TempDir,
    project: PathBuf,
    state: PathBuf,
}

impl Site {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("state-project");
        private_dir(&project);
        private_dir(&project.join("state"));
        fs::write(project.join(FILE), "ordinary input").unwrap();
        let state = temp.path().join("state");
        private_dir(&state);
        fs::write(state.join("old.json"), MARKER).unwrap();
        Self {
            temp,
            project,
            state,
        }
    }
    fn open(&self) -> WorkspaceRoots {
        WorkspaceRoots::open(&self.project, &self.state, &[]).unwrap()
    }

    fn move_state_into_project(&self) {
        fs::rename(
            self.project.join("state"),
            self.temp.path().join("original"),
        )
        .unwrap();
        fs::rename(&self.state, self.project.join("state")).unwrap();
        private_dir(&self.state);
    }
}

#[derive(Default, Debug, PartialEq)]
struct Sink {
    previews: Vec<String>,
    prepare: usize,
    record: usize,
    send: usize,
}

// A spy for host-side admission only; no model adapter or process is called.
fn assemble(site: &Site, state: &Path, writable: bool, sink: &mut Sink) -> Result<(), Error> {
    let roots = WorkspaceRoots::open(&site.project, state, &[])?;
    let w = roots.workspace(grant(FILE, writable), cmd())?;
    roots.verify()?;
    sink.previews.extend(w.files().map(str::to_owned));
    sink.previews
        .push(w.plan(Operation::Check)?.preview().to_string());
    let text = w.read(FILE)?;
    roots.verify()?;
    sink.prepare += 1;
    assert_eq!(text, "ordinary input");
    roots.verify()?;
    sink.record += 1;
    roots.verify()?;
    sink.send += 1;
    Ok(())
}

#[test]
fn reject_entire_combination_before_display_or_prepare() {
    let s = Site::new();
    let inside = s.project.join("state");
    fs::write(inside.join("old.json"), MARKER).unwrap();
    for state in [
        &s.project,
        &inside,
        &s.project.join("state/../state"),
        &s.temp.path().to_path_buf(),
    ] {
        for mode in [true, false] {
            let mut sink = Sink::default();
            assert_eq!(assemble(&s, state, mode, &mut sink), Err(Error::Denied));
            assert_eq!(sink, Sink::default());
        }
    }
    assert_eq!(fs::read_to_string(inside.join("old.json")).unwrap(), MARKER);
    let destination = s.temp.path().join("not-created");
    assert!(matches!(
        WorkspaceRoots::initialize(&s.project, &destination, &[&inside]).map_err(|e| e.reason),
        Err(Error::Denied)
    ));
    assert!(!destination.exists());
}

#[test]
fn initialization_is_explicit_and_bounded() {
    let s = Site::new();
    let missing = s.project.join("logs/sessions");
    let outside = s.temp.path().join("new/private");
    assert!(matches!(
        WorkspaceRoots::initialize(&s.project, missing, &[]).map_err(|e| e.reason),
        Err(Error::Denied)
    ));
    assert!(!s.project.join("logs").exists());
    assert!(matches!(
        WorkspaceRoots::open(&s.project, &outside, &[]),
        Err(Error::Denied)
    ));
    assert!(matches!(
        WorkspaceRoots::initialize(&s.project, outside.join("../other"), &[]).map_err(|e| e.reason),
        Err(Error::Denied)
    ));
    assert!(matches!(
        WorkspaceRoots::initialize(&s.project, &outside, &[s.state.as_path(); 8])
            .map_err(|e| e.reason),
        Err(Error::Limit)
    ));
    assert!(!outside.exists());
    let roots = WorkspaceRoots::initialize(&s.project, &outside, &[&s.state]).unwrap();
    let handle = roots.state_dir().unwrap();
    let m = handle.metadata().unwrap();
    assert_eq!(m.mode() & 0o7777, 0o700);
    assert_eq!(m.ino(), fs::metadata(&outside).unwrap().ino());
    fs::set_permissions(&s.state, Permissions::from_mode(0o755)).unwrap();
    assert_eq!(roots.verify(), Err(Error::Conflict));
    assert!(matches!(
        WorkspaceRoots::open(&s.project, &s.state, &[]),
        Err(Error::Denied)
    ));
}

#[test]
fn links_and_ancestor_aliases_cannot_admit_private_data() {
    let s = Site::new();
    let alias = s.temp.path().join("alias");
    symlink(&s.state, &alias).unwrap();
    for path in [alias.clone(), alias.join("other"), alias.join("../state")] {
        assert!(matches!(
            WorkspaceRoots::initialize(&s.project, path, &[]).map_err(|e| e.reason),
            Err(Error::Denied)
        ));
    }
    assert!(!s.state.join("other").exists());
    let base = s.temp.path().join("base");
    symlink(s.temp.path(), &base).unwrap();
    assert!(matches!(
        WorkspaceRoots::open(base.join("state-project"), s.project.join("state"), &[]),
        Err(Error::Denied)
    ));
    let roots = s.open();
    symlink(&s.state, s.project.join("link")).unwrap();
    fs::hard_link(s.state.join("old.json"), s.project.join("hard.json")).unwrap();
    for name in ["link/old.json", "hard.json", "../state/old.json"] {
        assert!(matches!(
            roots.workspace(grant(name, true), cmd()),
            Err(Error::Denied)
        ));
    }
    let d = roots.discovery(".", &["json"]).unwrap();
    let hits = d
        .inspect(Query::Literal(MARKER), &Cancellation::new())
        .unwrap();
    assert!(hits.files().is_empty());
    assert!(hits.has_omissions());
}

#[tokio::test]
async fn ordinary_names_work_and_the_same_host_can_reopen() {
    let s = Site::new();
    let mut sink = Sink::default();
    assemble(&s, &s.state, false, &mut sink).unwrap();
    assert_eq!((sink.prepare, sink.record, sink.send), (1, 1, 1));
    assert_eq!(sink.previews[0], FILE);
    assert!(!format!("{sink:?}").contains(MARKER));
    let roots = s.open();
    let mut w = roots.workspace(grant(FILE, true), cmd()).unwrap();
    let c = Cancellation::new();
    let op = || Operation::Write {
        path: FILE.into(),
        text: "new input".into(),
    };
    let plan = w.plan(op()).unwrap();
    assert!(!plan.preview().contains(MARKER));
    let old = w.plan(op()).unwrap();
    let id = w.identity().to_owned();
    assert!(matches!(
        w.execute(plan, &c).await,
        Ok(Effect::Written { .. })
    ));
    drop(w);
    roots.revoke();
    assert!(matches!(roots.state_dir(), Err(Error::Conflict)));
    let mut reopened = s.open().workspace(grant(FILE, true), cmd()).unwrap();
    assert_eq!(reopened.identity(), id);
    assert_eq!(reopened.read(FILE).unwrap(), "new input");
    assert_eq!(reopened.execute(old, &c).await, Err(Error::Conflict));
    assert_eq!(
        fs::read_to_string(s.state.join("old.json")).unwrap(),
        MARKER
    );
}

#[tokio::test]
async fn moved_state_denies_existing_plans_and_all_paths() {
    let s = Site::new();
    let roots = s.open();
    let c = Cancellation::new();
    let mut w = roots.workspace(grant(FILE, true), cmd()).unwrap();
    let d = roots.discovery(".", &["json"]).unwrap();
    let listed = d.inspect(Query::List, &c).unwrap();
    let found = &listed.files()[0];
    assert_eq!(d.read(found, &c).unwrap(), "ordinary input");
    let write = w
        .plan(Operation::Write {
            path: FILE.into(),
            text: "must not write".into(),
        })
        .unwrap();
    let check = w.plan(Operation::Check).unwrap();
    s.move_state_into_project();
    assert_eq!(w.read(FILE), Err(Error::Conflict));
    assert_eq!(w.fingerprint(), Err(Error::Conflict));
    assert!(matches!(w.edit_source(FILE, &c), Err(Error::Conflict)));
    assert!(matches!(w.plan(Operation::Check), Err(Error::Conflict)));
    assert!(matches!(w.start_check(check, &c), Err(Error::Conflict)));
    assert!(w.pending_check().is_none());
    assert_eq!(w.execute(write, &c).await, Err(Error::Conflict));
    assert!(matches!(
        git::GitSnapshot::capture(&s.project, &w, &c),
        Err(git::InspectError::Workspace(Error::Conflict))
    ));
    assert!(matches!(
        create::Target::open(&s.project, &w, "new.json", &c),
        Err(create::Error::Workspace(Error::Conflict))
    ));
    assert_eq!(d.read(found, &c), Err(Error::Conflict));
    for query in [Query::List, Query::Path("old"), Query::Literal(MARKER)] {
        assert!(matches!(d.inspect(query, &c), Err(Error::Conflict)));
    }
    assert_eq!(fs::read_to_string(s.project.join(FILE)).unwrap(), MARKER);
    fs::rename(s.project.join("state"), &s.state).unwrap();
    assert_eq!(roots.verify(), Err(Error::Conflict));
    assert_eq!(s.open().verify(), Ok(()));
}

#[test]
fn replacing_project_and_explicit_revocation_both_stop_access() {
    for revoke in [false, true] {
        let s = Site::new();
        let roots = s.open();
        let d = roots.discovery(".", &["json"]).unwrap();
        let w = roots.workspace(grant(FILE, false), cmd()).unwrap();
        if revoke {
            roots.clone().revoke();
        } else {
            fs::rename(&s.project, s.temp.path().join("moved")).unwrap();
            private_dir(&s.project);
        }
        assert!(matches!(
            d.inspect(Query::List, &Cancellation::new()),
            Err(Error::Conflict)
        ));
        assert_eq!(w.read(FILE), Err(Error::Conflict));
        assert!(matches!(
            roots.workspace(grant(FILE, true), cmd()),
            Err(Error::Conflict)
        ));
    }
}

#[tokio::test]
async fn takeover_through_a_link_and_early_cancellation() {
    let s = Site::new();
    let roots = s.open();
    let mut w = roots.workspace(grant(FILE, true), cmd()).unwrap();
    let c = Cancellation::new();
    let plan = w.plan(Operation::Check).unwrap();
    c.cancel();
    assert_eq!(w.execute(plan, &c).await, Err(Error::Cancelled));
    let check = w.plan(Operation::Check).unwrap();
    let original = s.temp.path().join("moved");
    fs::rename(&s.state, &original).unwrap();
    symlink(&original, &s.state).unwrap();
    assert_eq!(
        w.execute(check, &Cancellation::new()).await,
        Err(Error::Conflict)
    );
    assert!(w.pending_check().is_none());
}

#[tokio::test]
async fn approved_snapshot_contains_only_the_authorized_input() {
    let s = Site::new();
    let mut command = cmd();
    // The approved command lists all snapshot files before reading their bodies.
    command.argv = [
        "/usr/bin/find",
        ".",
        "-type",
        "f",
        "-print",
        "-exec",
        "/usr/bin/cat",
        "{}",
        ";",
    ]
    .map(str::to_owned)
    .to_vec();
    let mut w = s.open().workspace(grant(FILE, false), command).unwrap();
    let plan = w.plan(Operation::Check).unwrap();
    let effect = w.execute(plan, &Cancellation::new()).await.unwrap();
    assert_eq!(
        effect,
        Effect::Checked {
            status: loushang::hosting::Status::Passed,
            stdout: "./state/old.json\nordinary input".into(),
            stderr: String::new(),
            stdout_truncated: false,
            stderr_truncated: false
        }
    );
}

#[tokio::test]
async fn unrelated_state_replacement_stops_an_otherwise_valid_approval() {
    for operation in [
        Operation::Write {
            path: FILE.into(),
            text: "forbidden".into(),
        },
        Operation::Check,
    ] {
        let s = Site::new();
        let mut w = s.open().workspace(grant(FILE, true), cmd()).unwrap();
        let plan = w.plan(operation).unwrap();
        fs::rename(&s.state, s.temp.path().join("retired")).unwrap();
        private_dir(&s.state);
        assert_eq!(
            w.execute(plan, &Cancellation::new()).await,
            Err(Error::Conflict)
        );
        assert!(w.pending_check().is_none());
        assert_eq!(
            fs::read_to_string(s.project.join(FILE)).unwrap(),
            "ordinary input"
        );
    }
}

#[test]
fn discovery_rejects_before_visiting_a_moved_private_tree() {
    let s = Site::new();
    let d = s.open().discovery(".", &["json"]).unwrap();
    s.move_state_into_project();
    assert!(matches!(
        d.inspect(Query::Literal(MARKER), &Cancellation::new()),
        Err(Error::Conflict)
    ));
}

#[test]
fn d4_each_consumer_rejects_as_the_first_operation_after_change() {
    let c = Cancellation::new();
    for route in 0..4 {
        let s = Site::new();
        let roots = s.open();
        let w = roots.workspace(grant(FILE, true), cmd()).unwrap();
        let d = roots.discovery(".", &["json"]).unwrap();
        s.move_state_into_project();
        match route {
            0 => assert!(matches!(w.edit_source(FILE, &c), Err(Error::Conflict))),
            1 => assert!(matches!(d.inspect(Query::List, &c), Err(Error::Conflict))),
            2 => assert!(matches!(
                git::GitSnapshot::capture(&s.project, &w, &c),
                Err(git::InspectError::Workspace(Error::Conflict))
            )),
            _ => assert!(matches!(
                create::Target::open(&s.project, &w, "new.json", &c),
                Err(create::Error::Workspace(Error::Conflict))
            )),
        }
        assert!(!s.project.join("new.json").exists());
        assert_eq!(roots.verify(), Err(Error::Conflict));
    }
}

#[test]
fn d5_discovery_skips_final_link_and_revokes_old_result_on_read() {
    let s = Site::new();
    let roots = s.open();
    symlink(s.state.join("old.json"), s.project.join("alias.json")).unwrap();
    let d = roots.discovery(".", &["json"]).unwrap();
    let c = Cancellation::new();
    let found = d.inspect(Query::List, &c).unwrap();
    assert!(found.has_omissions());
    assert_eq!(found.files().len(), 1);
    let file = &found.files()[0];
    assert_eq!(file.path(), FILE);
    assert_eq!(d.read(file, &c).unwrap(), "ordinary input");
    s.move_state_into_project();
    assert_eq!(d.read(file, &c), Err(Error::Conflict));
    assert_eq!(roots.verify(), Err(Error::Conflict));
}

#[test]
fn standalone_and_managed_root_errors_keep_their_own_contract() {
    use loushang::hosting::{Workspace, discovery::Discovery};
    let s = Site::new();
    let too_long = s.temp.path().join("x".repeat(300));
    assert!(matches!(
        WorkspaceRoots::open(&too_long, &s.state, &[]),
        Err(Error::Limit)
    ));
    assert!(matches!(
        Workspace::open(&too_long, grant(FILE, false), cmd()),
        Err(Error::Denied)
    ));
    assert!(matches!(
        Discovery::open(&too_long, ".", &["json"]),
        Err(Error::Denied)
    ));
}

#[test]
fn raw_project_and_private_names_are_distinct_and_revalidated() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let s = Site::new();
    let named = |bytes: &[u8]| s.temp.path().join(OsStr::from_bytes(bytes));
    let (project, state, old) = (
        named(b"site-\xff"),
        named(b"site-\xfe"),
        named(b"site-\xfd"),
    );
    fs::rename(&s.project, &project).unwrap();
    fs::rename(&s.state, &old).unwrap();
    let roots = WorkspaceRoots::initialize(&project, &state, &[&old]).unwrap();
    assert_eq!(roots.project_path().unwrap(), project);
    let w = roots.workspace(grant(FILE, false), cmd()).unwrap();
    assert_eq!(w.read(FILE).unwrap(), "ordinary input");
    let id = w.identity().to_owned();
    fs::rename(&old, &s.state).unwrap();
    assert_eq!(w.read(FILE), Err(Error::Conflict));
    fs::rename(&s.state, &old).unwrap();
    assert_eq!(roots.verify(), Err(Error::Conflict));
    drop(w);
    assert!(roots.try_release().is_ok());
    let roots = WorkspaceRoots::open(project, state, &[&old]).unwrap();
    assert_eq!(
        roots
            .workspace(grant(FILE, false), cmd())
            .unwrap()
            .identity(),
        id
    );
    assert!(roots.try_release().is_ok());
}

#[test]
fn managed_configuration_rejects_invalid_commands_without_losing_the_binding() {
    let s = Site::new();
    let roots = s.open();
    let open = |command| roots.workspace(grant(FILE, false), command);
    let mut invalid = cmd();
    invalid.argv.clear();
    assert_eq!(open(invalid).err(), Some(Error::Denied));
    let mut invalid = cmd();
    invalid.timeout = Duration::ZERO;
    assert_eq!(open(invalid).err(), Some(Error::Limit));

    let reader = open(cmd()).unwrap();
    assert!(reader.can_check());
    assert!(!reader.writable(FILE));
    assert_eq!(
        reader
            .plan(Operation::Write {
                path: FILE.into(),
                text: "ignored".into()
            })
            .err(),
        Some(Error::Denied)
    );
    assert!(
        reader
            .plan(Operation::Check)
            .unwrap()
            .preview()
            .contains("/usr/bin/cat")
    );
    drop(reader);
    assert!(roots.try_release().is_ok());
}

#[tokio::test]
async fn managed_and_standalone_instances_do_not_exchange_authority() {
    use loushang::hosting::Workspace;
    let s = Site::new();
    let roots = s.open();
    let mut managed = roots.workspace(grant(FILE, false), cmd()).unwrap();
    // These independent instances operate only on synthetic public inputs.
    let configured = Workspace::open(&s.project, grant(FILE, false), cmd()).unwrap();
    let mut files = Workspace::open_files(&s.project, grant(FILE, false)).unwrap();
    assert_eq!(managed.identity(), configured.identity());
    assert_eq!(managed.fingerprint(), configured.fingerprint());
    assert_ne!(managed.identity(), files.identity());
    assert!(!files.can_check());

    let check = || managed.plan(Operation::Check).unwrap();
    let active = Cancellation::new();
    let cancelled = Cancellation::new();
    cancelled.cancel();
    assert_eq!(
        files.start_check(check(), &cancelled).err(),
        Some(Error::Cancelled)
    );
    assert_eq!(files.execute(check(), &active).await, Err(Error::Denied));
    assert!(files.pending_check().is_none());
    let pending = check();
    let stopped = check();
    let foreign = configured.plan(Operation::Check).unwrap();
    assert_eq!(
        managed.start_check(foreign, &active).err(),
        Some(Error::Conflict)
    );

    roots.revoke();
    assert_eq!(
        managed.start_check(stopped, &cancelled).err(),
        Some(Error::Cancelled)
    );
    assert_eq!(
        managed.execute(pending, &active).await,
        Err(Error::Conflict)
    );
    assert!(managed.pending_check().is_none());
    assert_eq!(managed.read(FILE), Err(Error::Conflict));
    drop(managed);
    assert!(roots.try_release().is_ok());
}
