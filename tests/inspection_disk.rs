//! Disk-only checks. Start with data written by a real session, without assuming file names.
use loushang::harness::{Action, Binding, Error, Session, State};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;
use std::sync::mpsc::sync_channel;
use tempfile::TempDir;

struct Fixture {
    dir: TempDir,
    binding: Binding,
    log: PathBuf,
    marker: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
        let binding = Binding {
            session: "disk-1".into(),
            product: "coding".into(),
            workspace: "local".into(),
            model: "local/model".into(),
        };
        let mut writer = Session::open(dir.path(), binding.clone()).unwrap();
        writer
            .apply(
                "begin",
                Action::Begin {
                    prompt: "original-prompt".into(),
                },
            )
            .unwrap();
        drop(writer);
        let (logs, markers): (Vec<_>, Vec<_>) = fs::read_dir(dir.path())
            .unwrap()
            .map(|item| item.unwrap().path())
            .partition(|file| {
                String::from_utf8_lossy(&fs::read(file).unwrap()).contains("original-prompt")
            });
        let [log]: [PathBuf; 1] = logs.try_into().unwrap();
        let [marker]: [PathBuf; 1] = markers.try_into().unwrap();
        Self {
            dir,
            binding,
            log,
            marker,
        }
    }

    fn expect_error(&self, expected: Error) {
        assert_eq!(
            Session::inspect(self.dir.path(), &self.binding).err(),
            Some(expected)
        );
    }
}

#[test]
fn a_missing_log_is_never_recreated_or_confused_with_an_absent_session() {
    let case = Fixture::new();
    let marker = fs::read(&case.marker).unwrap();
    fs::remove_file(&case.log).unwrap();
    case.expect_error(Error::Corrupt);
    assert_eq!(fs::read(&case.marker).unwrap(), marker);
    assert!(!case.log.exists());

    fs::write(&case.marker, []).unwrap();
    case.expect_error(Error::Busy);
    assert_eq!(fs::metadata(&case.marker).unwrap().len(), 0);
    assert!(!case.log.exists());
}

#[test]
fn reading_a_complete_log_does_not_repair_a_missing_marker() {
    let case = Fixture::new();
    fs::remove_file(&case.marker).unwrap();
    let before = fs::read(&case.log).unwrap();
    let view = Session::inspect(case.dir.path(), &case.binding)
        .unwrap()
        .unwrap();
    assert_eq!(view.revision(), 1);
    assert_eq!(view.state(), &State::Running);
    assert_eq!(fs::read(&case.log).unwrap(), before);
    assert!(!case.marker.exists());
}

#[test]
fn refuses_unsafe_directories_names_links_and_non_regular_files() {
    let case = Fixture::new();
    fs::set_permissions(case.dir.path(), fs::Permissions::from_mode(0o755)).unwrap();
    case.expect_error(Error::Denied);
    fs::set_permissions(case.dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
    for session in ["", "../disk-1", "a/b", "bad.name", &"x".repeat(97)] {
        let bad = Binding {
            session: session.into(),
            ..case.binding.clone()
        };
        assert!(Session::inspect(case.dir.path(), &bad).is_err());
    }

    let saved = case.dir.path().join("saved");
    fs::rename(&case.log, &saved).unwrap();
    symlink(&saved, &case.log).unwrap();
    case.expect_error(Error::Denied);
    fs::remove_file(&case.log).unwrap();
    fs::hard_link(&saved, &case.log).unwrap();
    case.expect_error(Error::Denied);
    fs::remove_file(&case.log).unwrap();
    fs::create_dir(&case.log).unwrap();
    case.expect_error(Error::Denied);

    fs::remove_dir(&case.log).unwrap();
    fs::remove_file(&case.marker).unwrap();
    symlink(&saved, &case.marker).unwrap();
    case.expect_error(Error::Denied);
}

#[test]
fn detects_content_damage_and_oversize_without_modifying_the_file() {
    let case = Fixture::new();
    let original = fs::read_to_string(&case.log).unwrap();
    let altered = original.replace("original-prompt", "modified-prompt");
    assert_ne!(original, altered);
    for damaged in [altered, "{".into(), String::new()] {
        fs::write(&case.log, &damaged).unwrap();
        case.expect_error(Error::Corrupt);
        assert_eq!(fs::read_to_string(&case.log).unwrap(), damaged);
    }
    let limit = 32 * 1024 * 1024;
    let file = fs::File::options().write(true).open(&case.log).unwrap();
    file.set_len(limit).unwrap();
    case.expect_error(Error::Corrupt);
    file.set_len(limit + 1).unwrap();
    case.expect_error(Error::Capacity);
    assert_eq!(file.metadata().unwrap().len(), limit + 1);
}

#[test]
fn a_reader_racing_each_commit_observes_a_complete_prefix_or_busy() {
    let case = Fixture::new();
    // Reopening the running session records one interruption before the race.
    let mut writer = Session::open(case.dir.path(), case.binding.clone()).unwrap();
    let mut expected = writer.since(0).unwrap().to_vec();
    assert_eq!(expected.len(), 2);
    assert_eq!(expected[1].action, Action::Interrupt);
    let (start, go) = sync_channel::<(String, Action)>(0);
    let (done, committed) = sync_channel(0);
    std::thread::scope(move |scope| {
        scope.spawn(move || {
            while let Ok((op, action)) = go.recv() {
                writer.apply(&op, action).unwrap();
                done.send(()).unwrap();
            }
        });
        for sequence in 3..=34 {
            let op = format!("event-{sequence}");
            let action = if sequence % 2 == 1 {
                Action::Begin {
                    prompt: format!("task-{sequence}"),
                }
            } else {
                Action::Finish {
                    success: true,
                    reason: "done".into(),
                }
            };
            expected.push(loushang::harness::Entry {
                sequence,
                op: op.clone(),
                action: action.clone(),
            });
            start.send((op, action)).unwrap();
            match Session::inspect(case.dir.path(), &case.binding) {
                Ok(Some(view)) => {
                    let n = view.revision();
                    assert!(n == sequence || n == sequence - 1);
                    assert_eq!(view.since(0).unwrap(), &expected[..n as usize]);
                    let state = if n % 2 == 1 {
                        State::Running
                    } else {
                        State::Idle
                    };
                    assert_eq!(view.state(), &state);
                }
                Err(Error::Busy) => {}
                _ => panic!("inspection lost a committed prefix"),
            }
            committed.recv().unwrap();
            let view = Session::inspect(case.dir.path(), &case.binding)
                .unwrap()
                .unwrap();
            assert_eq!(view.revision(), sequence);
            assert_eq!(view.since(0).unwrap(), expected);
        }
        drop(start);
    });
}

#[test]
fn refuses_directory_aliases_including_trailing_separators_and_intermediate_links() {
    let case = Fixture::new();
    let parent = tempfile::tempdir().unwrap();
    let alias = parent.path().join("alias");
    symlink(case.dir.path(), &alias).unwrap();
    for path in [alias.clone(), alias.join(""), alias.join(".")] {
        assert_eq!(
            Session::inspect(path, &case.binding).err(),
            Some(Error::Denied)
        );
    }
    let nested = case.dir.path().join("child");
    fs::create_dir(&nested).unwrap();
    fs::set_permissions(&nested, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(
        Session::inspect(alias.join("child"), &case.binding).err(),
        Some(Error::Denied)
    );
}

#[test]
fn absent_or_inaccessible_roots_do_not_mean_an_absent_session() {
    let case = Fixture::new();
    for path in [case.log.clone(), case.dir.path().join("absent")] {
        assert_eq!(
            Session::inspect(path, &case.binding).err(),
            Some(Error::Denied)
        );
    }
    if rustix::process::getuid().as_raw() != 0 {
        fs::set_permissions(case.dir.path(), fs::Permissions::from_mode(0o600)).unwrap();
        let denied = Session::inspect(case.dir.path(), &case.binding).err();
        fs::set_permissions(case.dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(denied, Some(Error::Denied));
    }
}
