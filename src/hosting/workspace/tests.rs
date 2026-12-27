//! Linux advisory locks owned by independent opens and processes.
use super::*;
use crate::hosting::trials::{self, Event};
use std::{fs, process};

fn open(root: &Path, names: &[&str]) -> Workspace {
    Workspace::open(
        root,
        names
            .iter()
            .map(|name| Grant {
                path: name.to_string(),
                writable: true,
            })
            .collect(),
        Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: Duration::from_secs(1),
        },
    )
    .unwrap()
}

fn write(w: &Workspace, target: &str) -> Plan {
    w.plan(Operation::Write {
        path: target.into(),
        text: "edited".into(),
    })
    .unwrap()
}

fn fixture() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("src")).unwrap();
    for name in ["src/a", "z", "other"] {
        fs::write(root.path().join(name), "initial").unwrap();
    }
    root
}

fn locked(file: &File) {
    assert!(matches!(file.try_lock(), Err(TryLockError::WouldBlock)));
}

fn exclusive(file: &File) {
    assert!(matches!(
        file.try_lock_shared(),
        Err(TryLockError::WouldBlock)
    ));
}

pub(super) fn available(file: &File) {
    file.try_lock().unwrap();
    file.unlock().unwrap();
}

#[test]
fn explicit_release_does_not_wait_for_duplicate_descriptors() {
    let root = fixture();
    let path = root.path().join("z");
    for exclusive in [false, true] {
        let check = File::open(&path).unwrap();
        let original = File::open(&path).unwrap();
        let duplicate = original.try_clone().unwrap();
        original.try_lock().unwrap();
        drop(original);
        locked(&check);
        duplicate.unlock().unwrap();
        available(&check);

        let owner = FileLock::acquire(File::open(&path).unwrap(), exclusive).unwrap();
        let duplicate = owner.0.try_clone().unwrap();
        locked(&check);
        drop(owner);
        available(&check);
        drop(duplicate);
    }
}

const CHILD: &str = "LOUSHANG_TEST_WORKSPACE_LOCK_PHASE";

// Wait for a fresh copy of this test binary. No FD is passed to it.
// An explicit exit code prevents a wrong test filter from counting as success.
fn probe(root: &Path, phase: &str) {
    let result = process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "hosting::workspace::tests::process_boundaries",
            "--nocapture",
        ])
        .env(CHILD, phase)
        .current_dir(root)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(42), "{result:?}");
}

fn receipt(plan: &Plan, before: &str) -> Effect {
    Effect::Written {
        before: format!("{:x}", Sha256::digest(before)),
        after: format!("{:x}", Sha256::digest("edited")),
        diff: plan.preview().to_owned(),
    }
}

async fn child(phase: &str) -> ! {
    let root = Path::new(".");
    let token = Cancellation::new();
    match phase {
        "before" | "published" => {
            let mut nested = open(Path::new("src"), &["a"]);
            let expected = if phase == "before" {
                "initial"
            } else {
                "edited"
            };
            assert_eq!(nested.read("a").unwrap(), expected);
            let plan = write(&nested, "a");
            assert_eq!(nested.execute(plan, &token).await, Err(Error::Conflict));
            // The original writer is still reading z, even after the rename.
            let mut dependency = open(root, &["z"]);
            let plan = write(&dependency, "z");
            assert_eq!(dependency.execute(plan, &token).await, Err(Error::Conflict));
            // Read/write conflict in the opposite direction. The first input
            // sorts ahead of src/a, so its exclusive lock must be unwound.
            let mut dependent = open(root, &["other", "src/a"]);
            let plan = write(&dependent, "other");
            assert_eq!(dependent.execute(plan, &token).await, Err(Error::Conflict));
            available(&File::open("other").unwrap());
            if phase == "before" {
                let mut independent = open(root, &["other", "z"]);
                let plan = write(&independent, "other");
                let expected = receipt(&plan, &independent.read("other").unwrap());
                assert_eq!(independent.execute(plan, &token).await, Ok(expected));
                assert_eq!(fs::read_to_string("other").unwrap(), "edited");
                available(&File::open("other").unwrap());
            }
        }
        "staged" | "lost" => {
            let mut w = open(root, &["src/a", "z"]);
            let staged = phase == "staged";
            trials::install(Some(Box::new(move |event| {
                if matches!(
                    (staged, event),
                    (true, Event::BeforeReplace) | (false, Event::Replaced)
                ) {
                    process::exit(42);
                }
                false
            })));
            let result = w.execute(write(&w, "src/a"), &token).await;
            panic!("missed exit point {result:?}");
        }
        "exit" => {
            let mut w = open(root, &["src/a", "z"]);
            let plan = write(&w, "src/a");
            let pending = w.execute(plan, &token);
            tokio::pin!(pending);
            tokio::select! {biased;
                result=&mut pending => panic!("expected the cancellation point, got {result:?}"),
                _=std::future::ready(())=>{}
            }
            locked(&File::open("src/a").unwrap());
            locked(&File::open("z").unwrap());
            // No Rust drops. The parent must still be able to relock immediately.
            process::exit(42);
        }
        _ => panic!("unknown child phase"),
    }
    process::exit(42);
}

#[tokio::test]
async fn process_boundaries() {
    if let Ok(phase) = std::env::var(CHILD) {
        child(&phase).await;
    }
    for fail_sync in [true, false] {
        let root = fixture();
        let r = root.path();
        let w = open(r, &["src/a", "z"]);
        let old = File::open(r.join("src/a")).unwrap();
        let token = Cancellation::new();
        let approved = write(&w, "src/a");
        let expected = receipt(&approved, "initial");
        let pending = w.write(approved, &token, |parent| {
            let current = File::open(r.join("src/a")).unwrap();
            assert_ne!(identity(&current).unwrap(), identity(&old).unwrap());
            exclusive(&old);
            exclusive(&current);
            probe(r, "published");
            // Cancellation after publication cannot undo a committed edit.
            token.cancel();
            if fail_sync {
                Err(std::io::Error::other("injected sync failure"))
            } else {
                parent.sync_all()
            }
        });
        tokio::pin!(pending);
        tokio::select! {biased;
            result=&mut pending => panic!("pre-commit result {result:?}"),
            _=std::future::ready(())=>{}
        }
        probe(r, "before");
        assert_eq!(fs::read_to_string(r.join("other")).unwrap(), "edited");
        // Pause again after the last target check, with the replacement staged.
        let parent = r.to_owned();
        let (seen, checkpoints) = std::sync::mpsc::channel();
        trials::install(Some(Box::new(move |event| {
            if matches!(event, Event::BeforeReplace) {
                let staged = staging_file(&parent);
                exclusive(&File::open(&staged).unwrap());
                probe(&parent, "before");
                seen.send(staged).unwrap();
            }
            false
        })));
        let result = pending.await;
        trials::take();
        assert!(!checkpoints.try_recv().unwrap().exists());
        if fail_sync {
            assert_eq!(result, Err(Error::Unknown));
        } else {
            assert_eq!(result, Ok(expected));
        }
        assert!(token.is_cancelled());
        assert_eq!(w.read("src/a").unwrap(), "edited");
        assert_eq!(w.read("z").unwrap(), "initial");
        available(&old);
        for name in ["src/a", "z"] {
            available(&File::open(r.join(name)).unwrap());
        }
    }
    let root = fixture();
    probe(root.path(), "exit");
    let mut w = open(root.path(), &["src/a", "z"]);
    assert_eq!(w.read("src/a").unwrap(), "initial");
    let plan = write(&w, "src/a");
    w.execute(plan, &Cancellation::new()).await.unwrap();
    assert_eq!(w.read("src/a").unwrap(), "edited");
    available(&File::open(root.path().join("z")).unwrap());
}

fn staging_file(root: &Path) -> PathBuf {
    let mut others = fs::read_dir(root.join("src"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path != &root.join("src/a"));
    let path = others.next().unwrap();
    assert!(others.next().is_none());
    path
}

#[test]
fn process_exit_can_leave_a_stage_or_an_unacknowledged_replacement() {
    for phase in ["staged", "lost"] {
        let root = fixture();
        let r = root.path();
        let old = File::open(r.join("src/a")).unwrap();
        probe(r, phase);
        available(&old);
        for name in ["src/a", "z"] {
            available(&File::open(r.join(name)).unwrap());
        }
        let observed = open(r, &["src/a", "z"]);
        assert_eq!(observed.read("z").unwrap(), "initial");
        if phase == "staged" {
            assert_eq!(observed.read("src/a").unwrap(), "initial");
            let left = staging_file(r);
            available(&File::open(&left).unwrap());
            assert_eq!(fs::read_to_string(left).unwrap(), "edited");
        } else {
            assert_eq!(observed.read("src/a").unwrap(), "edited");
            assert_eq!(fs::read_dir(r.join("src")).unwrap().count(), 1);
        }
        assert!(observed.latest.get().is_none());
    }
}

#[tokio::test]
async fn failed_partial_acquisition_releases_exclusive_and_shared_locks() {
    let root = fixture();
    let mut w = open(root.path(), &["other", "src/a", "z"]);
    let blocked = File::open(root.path().join("z")).unwrap();
    blocked.try_lock().unwrap();
    for target in ["other", "src/a", "z"] {
        let plan = write(&w, target);
        assert_eq!(
            w.execute(plan, &Cancellation::new()).await,
            Err(Error::Conflict)
        );
        for name in ["other", "src/a"] {
            available(&File::open(root.path().join(name)).unwrap());
        }
        assert_eq!(w.read(target).unwrap(), "initial");
    }
    blocked.unlock().unwrap();
    drop(blocked);
    let plan = write(&w, "src/a");
    w.execute(plan, &Cancellation::new()).await.unwrap();
    assert_eq!(w.read("src/a").unwrap(), "edited");
    assert_eq!(
        lock_error(TryLockError::Error(std::io::Error::other("unsupported"))),
        Error::Io
    );
}

#[tokio::test]
async fn root_under_search_only_ancestor_is_allowed() {
    let root = fixture();
    fs::set_permissions(root.path(), Permissions::from_mode(0o100)).unwrap();
    let mut w = open(&root.path().join("src"), &["a"]);
    let plan = write(&w, "a");
    w.execute(plan, &Cancellation::new()).await.unwrap();
    assert_eq!(w.read("a").unwrap(), "edited");
    fs::set_permissions(root.path(), Permissions::from_mode(0o700)).unwrap();
}

#[tokio::test]
async fn changed_mode_after_admission_cannot_publish_or_leave_staging_files() {
    let root = fixture();
    let dir = root.path().join("src");
    let path = dir.join("a");
    let mut w = open(&dir, &["a"]);
    for mode in [0o644, 0o600] {
        fs::set_permissions(&path, Permissions::from_mode(mode ^ 0o044)).unwrap();
        let token = Cancellation::new();
        let plan = write(&w, "a");
        let pending = w.execute(plan, &token);
        tokio::pin!(pending);
        tokio::select! {biased;
            result=&mut pending=>panic!("pre-commit result {result:?}"),
            _=std::future::ready(())=>{}
        }
        fs::set_permissions(&path, Permissions::from_mode(mode)).unwrap();
        assert_eq!(pending.await, Err(Error::Conflict));
        assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, mode);
        assert_eq!(fs::read_to_string(&path).unwrap(), "initial");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        available(&File::open(&path).unwrap());
    }
}

#[test]
fn path_errors_distinguish_resource_exhaustion_from_denial() {
    use rustix::io::Errno;
    for error in [Errno::MFILE, Errno::NFILE, Errno::IO, Errno::NOMEM] {
        assert_eq!(path_error(error), Error::Io);
    }
    for error in [Errno::LOOP, Errno::NOENT, Errno::ACCESS, Errno::NOTDIR] {
        assert_eq!(path_error(error), Error::Denied);
    }
}

#[tokio::test]
async fn replacement_keeps_target_mode_even_when_a_dependency_sorts_last() {
    let root = fixture();
    let target = root.path().join("src/a");
    let dependency = root.path().join("z");
    fs::set_permissions(&target, Permissions::from_mode(0o750)).unwrap();
    fs::set_permissions(&dependency, Permissions::from_mode(0o600)).unwrap();
    let mut workspace = open(root.path(), &["src/a", "z"]);
    let plan = write(&workspace, "src/a");
    workspace.execute(plan, &Cancellation::new()).await.unwrap();

    assert_eq!(fs::metadata(&target).unwrap().mode() & 0o777, 0o750);
    assert_eq!(fs::metadata(&dependency).unwrap().mode() & 0o777, 0o600);
    assert_eq!(fs::read_to_string(target).unwrap(), "edited");
    assert_eq!(fs::read_to_string(dependency).unwrap(), "initial");
}
