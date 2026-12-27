use loushang::harness::{Action, Binding, Error, SessionDirectory, State};
use rustix::{fs::inotify::*, io::Errno};
use std::{
    fs::{self, File, Permissions},
    mem::MaybeUninit,
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    path::Path,
};

fn private() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}

fn identity(file: &File) -> (u64, u64) {
    let metadata = file.metadata().unwrap();
    assert!(metadata.is_dir());
    (metadata.dev(), metadata.ino())
}

#[test]
fn invalid_path_or_open_error_never_calls_confirm() {
    let root = private();
    let path = root.path();
    symlink(path, path.join("alias")).unwrap();
    for invalid in [
        "relative".into(),
        path.join("missing"),
        path.join("alias"),
        path.join("alias/.."),
        path.join("..").join(path.file_name().unwrap()),
    ] {
        let result = SessionDirectory::scan_checked(&invalid, |_| panic!("not open"));
        assert_eq!(result.err(), Some(Error::Denied));
        assert_eq!(SessionDirectory::scan(&invalid).err(), Some(Error::Denied));
    }
    fs::set_permissions(path, Permissions::from_mode(0o750)).unwrap();
    let result = SessionDirectory::scan_checked(path, |_| panic!("not private"));
    assert_eq!(result.err(), Some(Error::Denied));
}

#[test]
fn only_the_confirmed_directory_is_enumerated() {
    let root = private();
    let path = root.path();
    let trusted = File::open(path).unwrap();
    let other = private();
    let wrong = File::open(other.path()).unwrap();
    fs::write(path.join("notes.lock"), []).unwrap();
    let watch = init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC).unwrap();
    add_watch(&watch, path, WatchFlags::ACCESS).unwrap();
    let mut buffer = [MaybeUninit::uninit(); 512];
    let mut events = Reader::new(watch, &mut buffer);
    let mut calls = 0;
    let rejected = SessionDirectory::scan_checked(path, |opened| {
        calls += 1;
        assert_eq!(identity(opened), identity(&trusted));
        identity(opened) == identity(&wrong)
    });
    assert_eq!(calls, 1);
    assert_eq!(rejected.err(), Some(Error::Stale));
    assert!(matches!(events.next(), Err(Errno::WOULDBLOCK)));

    let accepted = SessionDirectory::scan_checked(path, |opened| {
        calls += 1;
        assert!(matches!(events.next(), Err(Errno::WOULDBLOCK)));
        let expected = trusted;
        identity(opened) == identity(&expected)
    })
    .unwrap();
    assert_eq!(calls, 2);
    assert!(events.next().unwrap().events().contains(ReadFlags::ACCESS));
    assert_eq!(accepted.ids(), ["notes"]);
    assert_eq!(SessionDirectory::scan(path).unwrap().ids(), accepted.ids());
}

#[test]
fn refusal_precedes_the_shared_raw_name_limit() {
    let root = private();
    let path = root.path();
    let trusted = File::open(path).unwrap();
    for i in 0..4096 {
        fs::write(path.join(i.to_string()), []).unwrap();
    }
    let check = |file: &File| identity(file) == identity(&trusted);
    assert!(
        SessionDirectory::scan_checked(path, check)
            .unwrap()
            .ids()
            .is_empty()
    );
    fs::write(path.join("one-more"), []).unwrap();
    let refused = SessionDirectory::scan_checked(path, |_| false);
    assert_eq!(refused.err(), Some(Error::Stale));
    assert_eq!(
        SessionDirectory::scan_checked(path, check).err(),
        Some(Error::Capacity)
    );
    assert_eq!(SessionDirectory::scan(path).err(), Some(Error::Capacity));
}

fn binding() -> Binding {
    Binding {
        session: "draft".into(),
        workspace: "library".into(),
        product: "notes".into(),
        model: "offline".into(),
    }
}

fn recover(path: &Path, check: impl Fn(&File) -> bool) {
    let source = || SessionDirectory::scan_checked(path, &check).unwrap();
    let empty = source();
    let mut writer = empty.create(binding()).unwrap();
    assert!(empty.ids().is_empty());
    writer
        .apply(
            "first",
            Action::Begin {
                prompt: "notes".into(),
            },
        )
        .unwrap();
    let scan = source();
    assert_eq!(scan.ids(), ["draft"]);
    let item = scan.summary("draft").unwrap();
    assert_eq!(item.binding(), &binding());
    assert_eq!(item.state(), &State::Running);
    assert_eq!(source().prepare_resume(&item).err(), Some(Error::Stale));
    assert_eq!(
        scan.prepare_resume(&item).unwrap().resume().err(),
        Some(Error::Busy)
    );
    drop(writer);
    let selected = scan.prepare_resume(&item).unwrap();
    assert_eq!(selected.snapshot().binding(), &binding());
    let session = selected.resume().unwrap();
    assert_eq!(session.state(), &State::Idle);
    let recovered = session.since(item.revision()).unwrap();
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].action, Action::Interrupt);
    drop(session);
    assert_eq!(scan.preview(&item).err(), Some(Error::Stale));
    let fresh = scan.summary("draft").unwrap();
    let reopened = scan.prepare_resume(&fresh).unwrap().resume().unwrap();
    assert!(reopened.since(fresh.revision()).unwrap().is_empty());
}

#[test]
fn recovery_needs_the_current_selection_with_either_source() {
    let local = private();
    let pin = File::open(local.path()).unwrap();
    recover(local.path(), |file| identity(file) == identity(&pin));

    let delegated = private();
    let owner = std::rc::Rc::new(File::open(delegated.path()).unwrap());
    let grant = std::rc::Rc::downgrade(&owner);
    let check = |file: &File| {
        grant
            .upgrade()
            .is_some_and(|p| identity(file) == identity(&p))
    };
    recover(delegated.path(), check);
    drop(owner);
    assert_eq!(
        SessionDirectory::scan_checked(delegated.path(), check).err(),
        Some(Error::Stale)
    );
    let old = SessionDirectory::scan(delegated.path()).unwrap();
    assert_eq!(old.summary("draft").unwrap().revision(), 2);
}

#[test]
fn replacing_the_path_invalidates_both_scan_and_prepared_writer() {
    let parent = private();
    let path = parent.path().join("sessions");
    let moved = parent.path().join("moved");
    let make = || {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
    };
    make();
    let pin = File::open(&path).unwrap();
    let check = |file: &File| identity(file) == identity(&pin);
    let first = SessionDirectory::scan_checked(&path, check).unwrap();
    drop(first.create(binding()).unwrap());
    let scan = SessionDirectory::scan_checked(&path, check).unwrap();
    let item = scan.summary("draft").unwrap();
    let selected = scan.prepare_resume(&item).unwrap();
    let during = SessionDirectory::scan_checked(&path, |file| {
        fs::rename(&path, &moved).unwrap();
        make();
        check(file)
    });
    assert_eq!(during.err(), Some(Error::Stale));
    assert_eq!(selected.resume().err(), Some(Error::Stale));
    assert_eq!(scan.summary("draft").err(), Some(Error::Stale));
    assert_eq!(scan.create(binding()).err(), Some(Error::Stale));
    assert_eq!(
        SessionDirectory::scan_checked(&path, check).err(),
        Some(Error::Stale)
    );
    assert!(fs::read_dir(&path).unwrap().next().is_none());
    assert!(moved.join("draft.json").is_file());
}
