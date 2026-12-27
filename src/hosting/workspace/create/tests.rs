use super::*;
use crate::hosting::{
    Command, Grant, Operation, WorkspaceRoots,
    git::{Attribution, GitSnapshot},
};
use std::{cell::RefCell, fs, os::unix::fs::MetadataExt, process};

#[derive(Copy, Clone, PartialEq)]
pub(super) enum Step {
    Staged,
    BeforeLink,
    Linked,
    ReadBack,
}
type Action = (Step, Box<dyn FnOnce()>);
thread_local! { static ACTION:RefCell<Option<Action>>=const{RefCell::new(None)}; }
fn schedule(step: Step, f: impl FnOnce() + 'static) {
    assert!(ACTION.replace(Some((step, Box::new(f)))).is_none());
}
pub(super) fn checkpoint(step: Step) {
    if let Some((at, f)) = ACTION.take() {
        if at == step {
            f()
        } else {
            ACTION.set(Some((at, f)))
        }
    }
}

const NAME: &str = "tests/new";
pub(in crate::hosting::workspace) fn fixture() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    let r = t.path();
    fs::create_dir(r.join("tests")).unwrap();
    fs::write(r.join("input"), "before").unwrap();
    for args in [
        &[
            "init",
            "-q",
            "--template=",
            "--initial-branch=main",
            "--object-format=sha1",
        ][..],
        &["add", "input"],
        &["commit", "-qm", "fixture"],
    ] {
        let status = process::Command::new("/usr/bin/git")
            .env_clear()
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
            ])
            .args(args)
            .current_dir(r)
            .status()
            .unwrap();
        assert!(status.success())
    }
    t
}

fn open(r: &Path) -> Workspace {
    let missing = "/usr/bin/loushang-host06-nonexistent";
    assert!(!Path::new(missing).exists());
    Workspace::open(
        r,
        vec![Grant {
            path: "input".into(),
            writable: true,
        }],
        Command {
            argv: vec![missing.into()],
            timeout: std::time::Duration::from_secs(2),
        },
    )
    .unwrap()
}
fn prepare(r: &Path, w: &Workspace, c: &Cancellation) -> (Target, Plan) {
    let a = Target::open(r, w, NAME, c).unwrap();
    let p = a.plan(w, "contents", c).unwrap();
    (a, p)
}
fn busy(file: &Path) {
    let error = File::open(file).unwrap().try_lock().unwrap_err();
    assert!(matches!(error, fs::TryLockError::WouldBlock))
}

#[test]
fn independent_process_occupies_name_after_last_check() {
    let t = fixture();
    let r = t.path();
    let c = Cancellation::new();
    let mut w = open(r);
    let outside = r.join("candidate");
    fs::write(&outside, "other").unwrap();
    let original = outside.metadata().unwrap().ino();
    let (mut a, p) = prepare(r, &w, &c);
    let dest = r.join(NAME);
    schedule(Step::BeforeLink, move || {
        assert!(!dest.exists());
        assert!(
            process::Command::new("/usr/bin/mv")
                .env_clear()
                .arg(&outside)
                .arg(&dest)
                .status()
                .unwrap()
                .success()
        );
    });
    assert_eq!(
        a.execute(&mut w, p, &c).err(),
        Some(Error::Workspace(LocalError::Conflict))
    );
    assert!(ACTION.take().is_none());
    assert_eq!(r.join(NAME).metadata().unwrap().ino(), original);
    assert_eq!(fs::read(r.join(NAME)).unwrap(), b"other");
    assert_eq!(a.observe(&w, &c).unwrap(), Presence::Occupied);
}

#[test]
fn changes_under_advisory_lock_do_not_publish() {
    let t = fixture();
    let r = t.path();
    let c = Cancellation::new();
    let mut w = open(r);
    let (mut a, p) = prepare(r, &w, &c);
    let input = r.join("input");
    schedule(Step::Staged, move || {
        busy(&input);
        fs::write(input, "editor").unwrap()
    });
    assert_eq!(
        a.execute(&mut w, p, &c).err(),
        Some(Error::Workspace(LocalError::Conflict))
    );
    assert_eq!(fs::read(r.join("input")).unwrap(), b"editor");
    assert_eq!(fs::read_dir(r.join("tests")).unwrap().count(), 0);
    File::open(r.join("input")).unwrap().try_lock().unwrap();
}

#[test]
fn cancellation_before_and_after_link_and_locks_through_settlement() {
    for step in [Step::BeforeLink, Step::Linked] {
        let t = fixture();
        let r = t.path();
        let mut w = open(r);
        let c = Cancellation::new();
        let (mut a, p) = prepare(r, &w, &c);
        let signal = c.clone();
        let root = r.to_owned();
        schedule(step, move || {
            busy(&root.join("input"));
            if step == Step::Linked {
                busy(&root.join(NAME));
                assert_eq!(fs::read(root.join(NAME)).unwrap(), b"contents");
            }
            signal.cancel();
        });
        let result = a.execute(&mut w, p, &c);
        assert!(c.is_cancelled());
        if step == Step::BeforeLink {
            assert_eq!(result.err(), Some(Error::Workspace(LocalError::Cancelled)));
            assert!(!r.join(NAME).exists())
        } else {
            result.unwrap();
            assert_eq!(
                a.observe(&w, &Cancellation::new()).unwrap(),
                Presence::MatchesCreation
            );
            File::open(r.join(NAME)).unwrap().try_lock().unwrap();
        }
        File::open(r.join("input")).unwrap().try_lock().unwrap();
    }
}

#[test]
fn moved_parent_before_last_check_stops_but_after_it_means_unknown() {
    for step in [Step::Staged, Step::BeforeLink] {
        let t = fixture();
        let r = t.path();
        let c = Cancellation::new();
        let mut w = open(r);
        let (mut a, p) = prepare(r, &w, &c);
        let root = r.to_owned();
        schedule(step, move || {
            fs::rename(root.join("tests"), root.join("moved")).unwrap();
            fs::create_dir(root.join("tests")).unwrap();
            fs::write(root.join(NAME), "external").unwrap();
        });
        let outcome = a.execute(&mut w, p, &c).err();
        assert_eq!(fs::read(r.join(NAME)).unwrap(), b"external");
        assert_eq!(
            a.observe(&w, &c).err(),
            Some(Error::Workspace(LocalError::Conflict))
        );
        if step == Step::Staged {
            assert_eq!(outcome, Some(Error::Workspace(LocalError::Conflict)));
            assert!(!r.join("moved/new").exists());
        } else {
            assert_eq!(outcome, Some(Error::Workspace(LocalError::Unknown)));
            assert_eq!(fs::read(r.join("moved/new")).unwrap(), b"contents");
        }
    }
}

#[test]
fn replacement_after_publication_is_not_ours_even_with_identical_bytes() {
    let t = fixture();
    let r = t.path();
    let mut w = open(r);
    let c = Cancellation::new();
    let candidate = r.join("same");
    fs::write(&candidate, "contents").unwrap();
    let external = candidate.metadata().unwrap().ino();
    let (mut a, p) = prepare(r, &w, &c);
    let dest = r.join(NAME);
    schedule(Step::Linked, move || fs::rename(candidate, dest).unwrap());
    assert_eq!(
        a.execute(&mut w, p, &c).err(),
        Some(Error::Workspace(LocalError::Unknown))
    );
    assert_eq!(a.observe(&w, &c).unwrap(), Presence::Occupied);
    assert_eq!(r.join(NAME).metadata().unwrap().ino(), external);
}

#[tokio::test]
async fn busy_consumes_target_but_preserves_prior_write_until_the_next_attempt() {
    let t = fixture();
    let r = t.path();
    let mut w = open(r);
    let c = Cancellation::new();
    let before = GitSnapshot::capture(r, &w, &c).unwrap();
    let write = w
        .plan(Operation::Write {
            path: "input".into(),
            text: "after".into(),
        })
        .unwrap();
    w.execute(write, &c).await.unwrap();
    let attribution = |w: &Workspace| {
        before
            .compare(&GitSnapshot::capture(r, w, &c).unwrap())
            .unwrap()
            .paths[0]
            .attribution
    };
    let check = w
        .start_check(w.plan(Operation::Check).unwrap(), &c)
        .unwrap();
    let (mut a, p) = prepare(r, &w, &c);
    let stop = Cancellation::new();
    stop.cancel();
    assert_eq!(
        a.execute(&mut w, p, &stop).err(),
        Some(Error::Workspace(LocalError::Busy))
    );
    assert_eq!(w.finish_check(&check).await, Err(LocalError::Isolation));
    assert_eq!(
        a.plan(&w, "again", &c).err(),
        Some(Error::Workspace(LocalError::Conflict))
    );
    assert_eq!(attribution(&w), Attribution::MatchesWrite);
    let (mut b, p) = prepare(r, &w, &c);
    let mut other = open(r);
    let (mut foreign, q) = prepare(r, &other, &c);
    assert_eq!(
        foreign.execute(&mut w, q, &c).err(),
        Some(Error::Workspace(LocalError::Conflict))
    );
    assert_eq!(attribution(&w), Attribution::MatchesWrite);
    assert_eq!(
        b.execute(&mut w, p, &stop).err(),
        Some(Error::Workspace(LocalError::Cancelled))
    );
    assert_eq!(attribution(&w), Attribution::Unattributed);
    assert!(!r.join(NAME).exists());
    let (mut fresh, q) = prepare(r, &other, &c);
    fresh.execute(&mut other, q, &c).unwrap();
    assert_eq!(attribution(&other), Attribution::Unattributed);
}

#[test]
fn mount_boundary_rejects_real_procfs() {
    use rustix::{
        fs::{ResolveFlags, openat2},
        io::Errno,
    };
    let root = File::open("/").unwrap();
    assert_eq!(
        openat2(
            &root,
            "proc",
            OFlags::PATH,
            Mode::empty(),
            ResolveFlags::NO_XDEV
        )
        .unwrap_err(),
        Errno::XDEV
    );
    assert_eq!(
        access::descend(&root, "proc").err(),
        Some(Error::Workspace(LocalError::Denied))
    );
}

#[test]
fn process_exit_at_link_boundary_releases_locks_without_deleting_names() {
    const KEY: &str = "LOUSHANG_HOST06_TEST_CHILD";
    if let Some(raw) = std::env::var_os(KEY) {
        // Never interpret a stray environment flag as permission to write
        // in the checkout. Only accept a parent's unique, temporary fixture.
        let (stage, token) = raw.to_str().unwrap().split_once(':').unwrap();
        let step = match stage {
            "before" => Step::BeforeLink,
            "after" => Step::Linked,
            _ => panic!("invalid child stage"),
        };
        let id = uuid::Uuid::parse_str(token).unwrap();
        let r = std::env::current_dir().unwrap();
        assert_eq!(
            r.parent().unwrap(),
            std::env::temp_dir().canonicalize().unwrap()
        );
        let marker = r.join(format!(".host06-{id}"));
        assert!(fs::symlink_metadata(marker).unwrap().is_file());
        let mut w = open(&r);
        let c = Cancellation::new();
        let (mut a, p) = prepare(&r, &w, &c);
        schedule(step, || process::exit(47));
        let _ = a.execute(&mut w, p, &c);
        panic!("checkpoint missed")
    }
    for stage in ["before", "after"] {
        let t = fixture();
        let r = t.path();
        let id = uuid::Uuid::new_v4();
        File::create_new(r.join(format!(".host06-{id}"))).unwrap();
        let result = process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "hosting::workspace::create::tests::process_exit_at_link_boundary_releases_locks_without_deleting_names"])
            .env(KEY, format!("{stage}:{id}"))
            .current_dir(r)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(47), "{result:?}");
        File::open(r.join("input")).unwrap().try_lock().unwrap();
        if stage == "before" {
            assert_eq!(fs::read_dir(r.join("tests")).unwrap().count(), 0)
        } else {
            File::open(r.join(NAME)).unwrap().try_lock().unwrap();
            assert_eq!(fs::read(r.join(NAME)).unwrap(), b"contents");
            assert_eq!(
                Target::open(r, &open(r), NAME, &Cancellation::new()).err(),
                Some(Error::Workspace(LocalError::Conflict))
            );
        }
    }
}

fn managed(project: &Path, state: &Path) -> (WorkspaceRoots, Workspace) {
    fs::set_permissions(state, Permissions::from_mode(0o700)).unwrap();
    let roots = WorkspaceRoots::open(project, state, &[]).unwrap();
    let w = roots
        .workspace(
            vec![Grant {
                path: "input".into(),
                writable: false,
            }],
            Command {
                argv: vec!["/usr/bin/true".into()],
                timeout: std::time::Duration::from_secs(1),
            },
        )
        .unwrap();
    (roots, w)
}

fn release_after_target(roots: WorkspaceRoots, target: Target) {
    assert_eq!(roots.verify(), Err(LocalError::Conflict));
    let (busy, owner) = roots.try_release().err().unwrap();
    assert_eq!(busy, LocalError::Busy);
    drop(target);
    assert!(owner.try_release().is_ok());
}

#[test]
fn private_binding_revocation_orders_publication_and_retains_the_target() {
    for step in [Step::BeforeLink, Step::Linked, Step::ReadBack] {
        let project = fixture();
        let state = tempfile::tempdir().unwrap();
        let (roots, mut w) = managed(project.path(), state.path());
        let cancel = Cancellation::new();
        let (mut target, plan) = prepare(project.path(), &w, &cancel);
        let stop = roots.clone();
        schedule(step, move || stop.revoke());
        let result = target.execute(&mut w, plan, &cancel);
        assert!(ACTION.take().is_none());
        assert!(!cancel.is_cancelled());
        let file = project.path().join(NAME);
        if step == Step::BeforeLink {
            assert_eq!(result.err(), Some(Error::Workspace(LocalError::Conflict)));
            assert!(!file.exists());
        } else {
            assert_eq!(fs::read(&file).unwrap(), b"contents");
            File::open(file).unwrap().try_lock().unwrap();
            assert_eq!(result.err(), Some(Error::Workspace(LocalError::Unknown)));
        }
        assert!(target.witness.is_none());
        drop(w);
        release_after_target(roots, target);
    }
}

#[test]
fn private_binding_revocation_after_readback_blocks_observation() {
    let project = fixture();
    let state = tempfile::tempdir().unwrap();
    let (roots, mut w) = managed(project.path(), state.path());
    let cancel = Cancellation::new();
    let (mut target, plan) = prepare(project.path(), &w, &cancel);
    target.execute(&mut w, plan, &cancel).unwrap();
    let stop = roots.clone();
    schedule(Step::ReadBack, move || stop.revoke());
    let result = target.observe(&w, &cancel);
    assert!(ACTION.take().is_none());
    assert!(!cancel.is_cancelled());
    assert_eq!(fs::read(project.path().join(NAME)).unwrap(), b"contents");
    assert_eq!(result, Err(Error::Workspace(LocalError::Conflict)));
    drop(w);
    release_after_target(roots, target);
}
