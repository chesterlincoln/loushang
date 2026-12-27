use super::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;

fn private() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}

#[test]
fn unverifiable_is_not_stale() {
    use crate::harness::Error;
    assert_eq!(checkpoint_error(Error::Stale), SaveError::Stale);
    assert_eq!(checkpoint_error(Error::Io), SaveError::Unavailable);
}

#[test]
fn unsupported_staging_leaves_no_visible_file() {
    let dir = private();
    let path = dir.path().join("not_a_folder");
    fs::write(&path, "occupied").unwrap();
    let file = File::open(&path).unwrap();
    assert_eq!(stage(&file, "secret").unwrap_err(), SaveError::Unavailable);
    assert_eq!(fs::read(path).unwrap(), b"occupied");
    assert_eq!(dir.path().read_dir().unwrap().count(), 1);
}

#[test]
fn published_but_directory_sync_failed_means_unknown() {
    use rustix::fs::{Mode, OFlags, open};
    let dir = private();
    let path = dir.path();
    let target = File::from(
        open(
            path,
            OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .unwrap(),
    );
    let ready = stage(&target, "complete").unwrap();
    assert_eq!(reveal(ready, &target, "report"), Err(SaveError::Unknown));
    assert_eq!(fs::read(path.join("report")).unwrap(), b"complete");
}

#[test]
fn concurrent_publication_keeps_exactly_one_complete_copy() {
    let dir = private();
    let folder = File::open(dir.path()).unwrap();
    let ready = std::sync::Barrier::new(2);
    let publish = |text| {
        ready.wait();
        let file = stage(&folder, text).unwrap();
        reveal(file, &folder, "report")
    };
    let results = std::thread::scope(|s| {
        let first = s.spawn(|| publish("left"));
        let second = publish("right");
        (first.join().unwrap(), second)
    });
    let winner = match results {
        (Ok(()), Err(SaveError::Occupied)) => "left",
        (Err(SaveError::Occupied), Ok(())) => "right",
        _ => panic!("unexpected outcome: {results:?}"),
    };
    assert_eq!(
        fs::read_to_string(dir.path().join("report")).unwrap(),
        winner
    );
    assert_eq!(dir.path().read_dir().unwrap().count(), 1);
}
