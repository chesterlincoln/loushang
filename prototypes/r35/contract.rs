use loushang::hosting::{
    Cancellation, Error, WorkspaceRoots,
    discovery::{Location, Omission, Query},
};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
};
use tempfile::TempDir;

fn private() -> TempDir {
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}

#[test]
fn locate_without_a_file_list_then_expand_context() {
    let (repo, state, history) = (private(), private(), private());
    for dir in [&state, &history] {
        fs::write(dir.path().join("note.rs"), "tax(private)").unwrap();
    }
    symlink(state.path().join("note.rs"), repo.path().join("link.rs")).unwrap();
    fs::hard_link(history.path().join("note.rs"), repo.path().join("alias.rs")).unwrap();
    let path = repo.path().join("price.rs");
    fs::write(&path, "核\r\ntax()\r\n\nend").unwrap();
    let roots = WorkspaceRoots::open(repo.path(), state.path(), &[history.path()]).unwrap();
    let scope = roots.discovery(".", &["rs"]).unwrap();
    let cancel = Cancellation::new();
    let report = scope.inspect(Query::Literal("tax"), &cancel).unwrap();
    assert_eq!(report.omissions(), &[Omission::Excluded]);
    assert_eq!(report.files().len(), 1);
    let hit = &report.files()[0];
    assert_eq!(hit.path(), "price.rs");
    assert_eq!(hit.locations(), &[Location { line: 2, byte: 5 }]);
    let line = scope.read_lines(hit, 2..=2, &cancel).unwrap();
    assert_eq!(line.text(), "tax()\r\n");
    assert_eq!(line.total_lines(), 4);
    let later = scope.read_lines(hit, 3..=usize::MAX, &cancel).unwrap();
    assert_eq!(later.text(), "\nend");
    assert_eq!(line.digest(), later.digest());

    let other = roots.discovery(".", &["rs"]).unwrap();
    assert_eq!(
        other.read_lines(hit, 1..=1, &cancel).err(),
        Some(Error::Denied)
    );
    drop(other);
    fs::write(repo.path().join("new.rs"), fs::read(&path).unwrap()).unwrap();
    fs::rename(repo.path().join("new.rs"), &path).unwrap();
    assert_eq!(
        scope.read_lines(hit, 2..=2, &cancel).err(),
        Some(Error::Conflict)
    );
    let fresh = scope.inspect(Query::Literal("tax"), &cancel).unwrap();
    let next = &fresh.files()[0];
    assert_eq!(
        scope.read_lines(next, 2..=2, &cancel).unwrap().digest(),
        line.digest()
    );
    fs::write(&path, "核\r\ntax()\r\n\nnew").unwrap();
    assert_eq!(
        scope.read_lines(next, 2..=2, &cancel).err(),
        Some(Error::Conflict)
    );
    let changed = scope.inspect(Query::Literal("tax"), &cancel).unwrap();
    let current = &changed.files()[0];
    let same_line = scope.read_lines(current, 2..=2, &cancel).unwrap();
    assert_eq!(same_line.text(), line.text());
    assert_ne!(same_line.digest(), line.digest());
    roots.revoke();
    assert_eq!(
        scope.read_lines(current, 2..=2, &cancel).err(),
        Some(Error::Conflict)
    );
    drop(scope);
    assert!(roots.try_release().is_ok());
}

#[test]
fn no_match_single_file_omissions_and_failed_scan_are_distinct() {
    let (repo, state) = (private(), private());
    let roots = WorkspaceRoots::open(repo.path(), state.path(), &[]).unwrap();
    let scope = roots.discovery(".", &["rs"]).unwrap();
    let cancel = Cancellation::new();
    let inspect = || scope.inspect(Query::Literal("x"), &cancel);
    let empty = inspect().unwrap();
    assert!(empty.files().is_empty());
    assert!(!empty.has_omissions());
    assert!(empty.omissions().is_empty());
    let file = repo.path().join("lib.rs");
    fs::write(&file, b"x\0").unwrap();
    assert_eq!(inspect().unwrap().omissions(), &[Omission::NonText]);
    let max = format!("{}\nx", "a".repeat(262142));
    fs::write(&file, max).unwrap();
    let exact = inspect().unwrap();
    assert!(!exact.has_omissions());
    let tail = scope.read_lines(&exact.files()[0], 2..=2, &cancel).unwrap();
    assert_eq!(tail.text(), "x");
    fs::write(&file, vec![b'x'; 262145]).unwrap();
    assert_eq!(inspect().unwrap().omissions(), &[Omission::TooLarge]);
    fs::write(repo.path().join("invalid.rs"), [0xff]).unwrap();
    fs::write(repo.path().join("binary.rs"), [0]).unwrap();
    fs::write(repo.path().join("config.txt"), "x").unwrap();
    fs::write(&file, "x".repeat(4096)).unwrap();
    let mixed = inspect().unwrap();
    assert!(mixed.has_omissions());
    assert_eq!(mixed.files().len(), 1);
    assert_eq!(mixed.files()[0].locations().len(), 4096);
    assert_eq!(mixed.omissions().len(), 2);
    assert!(mixed.omissions().contains(&Omission::Excluded));
    assert!(mixed.omissions().contains(&Omission::NonText));
    fs::write(&file, "x".repeat(4097)).unwrap();
    assert_eq!(inspect().err(), Some(Error::Limit));
}

#[test]
fn path_selection_empty_file_invalid_ranges_and_cancellation() {
    let (repo, state) = (private(), private());
    fs::write(repo.path().join("empty.rs"), "").unwrap();
    fs::write(repo.path().join("one.rs"), "一\n").unwrap();
    fs::write(repo.path().join("two.rs"), [0]).unwrap();
    let roots = WorkspaceRoots::open(repo.path(), state.path(), &[]).unwrap();
    let scope = roots.discovery(".", &["rs"]).unwrap();
    let cancel = Cancellation::new();
    let report = scope.inspect(Query::Path(".rs"), &cancel).unwrap();
    assert!(!report.has_omissions());
    let files = report.files();
    let empty = scope.read_lines(&files[0], 1..=2, &cancel).unwrap();
    assert_eq!((empty.text(), empty.total_lines()), ("", 0));
    let hit = &files[1];
    let past = scope.read_lines(hit, 2..=3, &cancel).unwrap();
    assert_eq!((past.text(), past.total_lines()), ("", 1));
    assert_eq!(
        scope.read_lines(hit, 0..=1, &cancel).err(),
        Some(Error::Denied)
    );
    let first = 3;
    assert_eq!(
        scope.read_lines(hit, first..=2, &cancel).err(),
        Some(Error::Denied)
    );
    assert_eq!(
        scope.read_lines(&files[2], 1..=1, &cancel).err(),
        Some(Error::Denied)
    );
    cancel.cancel();
    assert_eq!(
        scope.read_lines(hit, 0..=1, &cancel).err(),
        Some(Error::Cancelled)
    );
    assert_eq!(
        scope.inspect(Query::List, &cancel).err(),
        Some(Error::Cancelled)
    );
}
