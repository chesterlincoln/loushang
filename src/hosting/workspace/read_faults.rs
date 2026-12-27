//! Single-use test reader selected after the input's initial metadata check.
use super::*;
use crate::hosting::trials;
use std::{cell::RefCell, fs, io, process};

type Action = Box<dyn FnOnce(&File) -> Option<(&'static [u8], io::ErrorKind)>>;
thread_local! {
    static NEXT: RefCell<Option<(usize, Action)>> = const { RefCell::new(None) };
}
fn schedule(n: usize, f: Action) {
    assert!(n > 0 && NEXT.replace(Some((n, f))).is_none());
}

struct Failure(io::ErrorKind);
impl Read for Failure {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(self.0.into())
    }
}

pub(super) fn source(file: &File) -> Box<dyn Read + '_> {
    if let Some((left, action)) = NEXT.take() {
        if left > 1 {
            schedule(left - 1, action);
        } else if let Some((prefix, error)) = action(file) {
            return Box::new(prefix.chain(Failure(error)));
        }
    }
    Box::new(file)
}

fn fixture() -> (tempfile::TempDir, Workspace) {
    let dir = tempfile::tempdir().unwrap();
    let grants = ["config", "reference"].map(|name| {
        fs::write(dir.path().join(name), name).unwrap();
        Grant {
            path: name.into(),
            writable: name == "config",
        }
    });
    let w = Workspace::open(
        dir.path(),
        grants.into(),
        Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: Duration::from_secs(1),
        },
    )
    .unwrap();
    (dir, w)
}

#[test]
fn failed_body_never_delivers_or_decodes_a_prefix() {
    use io::ErrorKind::*;
    let (_dir, w) = fixture();
    for (error, expected) in [
        (Other, Error::Io),
        (WouldBlock, Error::Io),
        (InvalidData, Error::Io),
        (PermissionDenied, Error::Denied),
    ] {
        for prefix in [b"".as_slice(), b"config", b"\xff"] {
            schedule(1, Box::new(move |_| Some((prefix, error))));
            assert_eq!(w.read("config"), Err(expected));
            assert_eq!(w.read("config").unwrap(), "config");
        }
    }
}

#[test]
fn growth_at_the_bound_preserves_decoding_before_length_check() {
    let (dir, w) = fixture();
    for (suffix, expected) in [("a", Error::Conflict), ("价", Error::Denied)] {
        let path = dir.path().join("config");
        fs::write(&path, vec![b'a'; MAX_FILE]).unwrap();
        schedule(
            1,
            Box::new(move |_| {
                fs::OpenOptions::new()
                    .append(true)
                    .open(path)
                    .unwrap()
                    .write_all(suffix.as_bytes())
                    .unwrap();
                None
            }),
        );
        assert_eq!(w.read("config"), Err(expected));
        assert_eq!(w.read("config"), Err(Error::Limit));
    }
}

#[tokio::test]
async fn non_target_failure_precedes_owner_spawn_and_preserves_previous_receipt() {
    let (_dir, mut w) = fixture();
    let c = Cancellation::new();
    let receipt = change(&mut w, &c).await;
    for direct in [true, false] {
        let plan = w.plan(Operation::Check).unwrap();
        // Pending::start consumes this marker before spawning the owner.
        trials::install(Some(Box::new(|_| false)));
        schedule(2, Box::new(|_| Some((b"", io::ErrorKind::Other))));
        let error = if direct {
            w.start_check(plan, &c).err()
        } else {
            w.execute(plan, &c).await.err()
        };
        assert!(trials::take().is_some());
        assert_eq!(error, Some(Error::Io));
        assert!(w.pending_check().is_none());
        assert!(w.latest.get().is_some());
        assert_eq!(w.read("config").unwrap(), "written");
    }
    assert!(matches!(receipt, Effect::Written { .. }));
}

fn write(text: &str) -> Operation {
    Operation::Write {
        path: "config".into(),
        text: text.into(),
    }
}
async fn change(w: &mut Workspace, c: &Cancellation) -> Effect {
    let plan = w.plan(write("written")).unwrap();
    let effect = w.execute(plan, c).await.unwrap();
    assert!(w.latest.get().is_some());
    effect
}

fn fail_locked(root: &Path, round: usize, staged: bool) {
    let root = root.to_owned();
    let reference = root.join("reference").metadata().unwrap().ino();
    // Each sample reads config, then the independent read-only reference.
    schedule(
        2 * round,
        Box::new(move |file| {
            assert_eq!(file.metadata().unwrap().ino(), reference);
            for name in ["config", "reference"] {
                assert!(matches!(
                    File::open(root.join(name)).unwrap().try_lock(),
                    Err(TryLockError::WouldBlock)
                ));
            }
            let visible = fs::read_dir(&root).unwrap().count();
            assert_eq!(
                visible,
                2 + usize::from(root.join(".git").exists()) + usize::from(staged)
            );
            Some((b"ref", io::ErrorKind::Other))
        }),
    );
}
fn released(root: &Path, w: &Workspace, original: &str) {
    assert!(NEXT.take().is_none());
    assert_eq!(
        fs::read_dir(root).unwrap().count(),
        2 + usize::from(root.join(".git").exists())
    );
    for name in ["config", "reference"] {
        File::open(root.join(name)).unwrap().try_lock().unwrap();
    }
    assert_eq!(w.fingerprint().unwrap(), original);
    assert_eq!(w.read("config").unwrap(), "written");
    assert!(w.latest.get().is_none());
}

#[tokio::test]
async fn all_write_samples_release_both_locks_and_clear_the_witness() {
    for round in 1..=3 {
        let (dir, mut w) = fixture();
        let c = Cancellation::new();
        let prior = change(&mut w, &c).await;
        let plan = w.plan(write("next")).unwrap();
        let input = plan.fingerprint().to_owned();
        fail_locked(dir.path(), round, round > 1);
        assert_eq!(w.execute(plan, &c).await, Err(Error::Io));
        released(dir.path(), &w, &input);
        assert!(matches!(prior, Effect::Written { .. }));
        let fresh = w.plan(write("next")).unwrap();
        fs::write(dir.path().join("reference"), "external").unwrap();
        assert_eq!(w.execute(fresh, &c).await, Err(Error::Conflict));
        assert_eq!(w.read("config").unwrap(), "written");
    }
}

fn init(root: &Path) {
    for args in [
        &[
            "init",
            "-q",
            "--template=",
            "--initial-branch=main",
            "--object-format=sha1",
        ][..],
        &["add", "config", "reference"],
        &["commit", "-qm", "initial"],
    ] {
        assert!(
            process::Command::new("/usr/bin/git")
                .current_dir(root)
                .env_clear()
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .args([
                    "-c",
                    "user.name=Fixture",
                    "-c",
                    "user.email=test@example.invalid",
                    "-c",
                    "core.hooksPath=/dev/null"
                ])
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    }
}

#[tokio::test]
async fn create_faults_do_not_extend_or_revive_a_grant() {
    use create::{Error::Workspace as Local, Presence, Target};
    let (dir, mut w) = fixture();
    let root = dir.path();
    init(root);
    let c = Cancellation::new();
    let fail = || schedule(2, Box::new(|_| Some((b"", io::ErrorKind::Other))));
    let open = |w: &Workspace| Target::open(root, w, "new", &c);
    fail();
    assert_eq!(open(&w).err(), Some(Local(Error::Io)));
    let grant = open(&w).unwrap();
    fail();
    assert_eq!(grant.plan(&w, "data", &c).err(), Some(Local(Error::Io)));
    for round in 1..=2 {
        change(&mut w, &c).await;
        let mut grant = open(&w).unwrap();
        let first = grant.plan(&w, "data", &c).unwrap();
        let duplicate = grant.plan(&w, "data", &c).unwrap();
        fail_locked(root, round, false); // staging uses an unnamed inode
        assert_eq!(
            grant.execute(&mut w, first, &c).err(),
            Some(Local(Error::Io))
        );
        released(root, &w, grant.fingerprint());
        assert_eq!(grant.observe(&w, &c).unwrap(), Presence::Absent);
        assert_eq!(
            grant.execute(&mut w, duplicate, &c).err(),
            Some(Local(Error::Conflict))
        );
        assert_eq!(
            grant.plan(&w, "data", &c).err(),
            Some(Local(Error::Conflict))
        );
        assert!(!root.join("new").exists());
    }
    let mut fresh = open(&w).unwrap();
    let approved = fresh.plan(&w, "accepted", &c).unwrap();
    fresh.execute(&mut w, approved, &c).unwrap();
    assert_eq!(fresh.observe(&w, &c).unwrap(), Presence::MatchesCreation);
    assert_eq!(w.read("new"), Err(Error::Denied));
}

#[tokio::test]
async fn file_only_check_never_samples_a_body_or_starts_an_owner() {
    let (dir, configured) = fixture();
    let grants = configured.files().map(|path| Grant {
        path: path.into(),
        writable: configured.writable(path),
    });
    let mut w = Workspace::open_files(dir.path(), grants.collect()).unwrap();
    let cancel = Cancellation::new();
    let direct = configured.plan(Operation::Check).unwrap();
    let via_execute = configured.plan(Operation::Check).unwrap();

    // Keep both probes armed across all three rejections. A swallowed read
    // error would consume the first probe and make the final read succeed.
    schedule(1, Box::new(|_| Some((b"", io::ErrorKind::Other))));
    trials::install(Some(Box::new(|_| false)));
    assert_eq!(w.plan(Operation::Check).err(), Some(Error::Denied));
    assert_eq!(w.start_check(direct, &cancel).err(), Some(Error::Denied));
    assert_eq!(w.execute(via_execute, &cancel).await, Err(Error::Denied));
    assert!(w.pending_check().is_none());
    assert!(trials::take().is_some());
    assert_eq!(w.read("config"), Err(Error::Io));
    assert_eq!(w.read("config").unwrap(), "config");
}

mod save;

#[test]
fn copy_rejects_incomplete_input_and_revocation_during_sampling() {
    use crate::hosting::{WorkspaceRoots, edit::Replacement};
    let dir = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("title"), "book").unwrap();
    let roots = WorkspaceRoots::initialize(dir.path(), state.path().join("private"), &[]).unwrap();
    let w = roots
        .workspace_files(vec![Grant {
            path: "title".into(),
            writable: false,
        }])
        .unwrap();
    let c = Cancellation::new();
    let change = [Replacement {
        byte: 0,
        expected: "book",
        text: "shelf",
    }];
    let source = w.copy_source("title", &c).unwrap();
    schedule(1, Box::new(|_| Some((b"bo", io::ErrorKind::Other))));
    assert_eq!(w.prepare_copy(&source, &change, &c), Err(Error::Io));
    assert_eq!(w.prepare_copy(&source, &change, &c).unwrap(), "shelf");
    let owner = roots.clone();
    schedule(
        1,
        Box::new(move |_| {
            owner.revoke();
            None
        }),
    );
    assert_eq!(w.prepare_copy(&source, &change, &c), Err(Error::Conflict));
    assert!(NEXT.take().is_none());
    drop(w);
    assert!(roots.try_release().is_ok());
    assert_eq!(fs::read(dir.path().join("title")).unwrap(), b"book");
}
