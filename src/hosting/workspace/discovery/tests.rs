use super::*;
use std::{
    cell::RefCell,
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    process,
};

thread_local! {
    static ACTION: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
}

// Synchronous calls stay on the test thread. Interleave one operation
// between the final read syscall and both post-read identity checks.
pub(super) fn after_read() {
    if let Some(action) = ACTION.take() {
        action()
    }
}
fn schedule(action: impl FnOnce() + 'static) {
    assert!(ACTION.replace(Some(Box::new(action))).is_none())
}

fn fixture() -> (tempfile::TempDir, Discovery, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let src = root.path().join("src");
    fs::create_dir(&src).unwrap();
    let file = src.join("code.rs");
    fs::write(&file, "needle").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    let access = Discovery::open(root.path(), "src", &["rs"]).unwrap();
    (root, access, file)
}

#[test]
fn digest_is_verified_independently_of_metadata() {
    let (_root, access, _) = fixture();
    let c = Cancellation::new();
    let mut report = access.inspect(Query::Literal("needle"), &c).unwrap();
    let found = &mut report.files[0];
    assert_eq!(access.read(found, &c).unwrap(), "needle");
    found.digest.as_mut().unwrap()[0] ^= 1;
    assert_eq!(access.read(found, &c), Err(Error::Conflict));
}

#[test]
fn in_flight_cancellation_discards_both_results() {
    let (_root, access, _) = fixture();
    let c = Cancellation::new();
    let signal = c.clone();
    schedule(move || signal.cancel());
    assert_eq!(
        access.inspect(Query::Literal("needle"), &c).err(),
        Some(Error::Cancelled)
    );
    assert!(c.is_cancelled());
    let c = Cancellation::new();
    let report = access.inspect(Query::List, &c).unwrap();
    let signal = c.clone();
    schedule(move || signal.cancel());
    assert_eq!(access.read(&report.files[0], &c), Err(Error::Cancelled));
    assert!(c.is_cancelled());
    assert_eq!(
        access.read(&report.files[0], &Cancellation::new()).unwrap(),
        "needle"
    );
}

#[test]
fn edits_or_mode_change_during_a_scan_prevent_delivery() {
    for change in ["edit", "replace", "mode", "tree"] {
        let (root, access, path) = fixture();
        let src = root.path().join("src");
        let spare = root.path().join("other");
        schedule(move || match change {
            "edit" => fs::write(path, "different").unwrap(),
            "replace" => {
                fs::write(&spare, "needle").unwrap();
                fs::rename(spare, path).unwrap();
            }
            "mode" => fs::set_permissions(path, fs::Permissions::from_mode(0o400)).unwrap(),
            "tree" => {
                fs::rename(&src, &spare).unwrap();
                fs::create_dir(&src).unwrap();
                fs::write(path, "needle").unwrap();
            }
            _ => unreachable!(),
        });
        assert_eq!(
            access
                .inspect(Query::Literal("needle"), &Cancellation::new())
                .err(),
            Some(Error::Conflict),
            "{change}"
        );
        assert!(ACTION.take().is_none());
    }
}

#[test]
fn ancestor_alias_back_to_identical_root_invalidates_pending_read() {
    let t = tempfile::tempdir().unwrap();
    let parent = t.path().join("parent");
    let moved = t.path().join("other");
    let root = parent.join("repo");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("a.rs"), "needle").unwrap();
    let access = Discovery::open(root, ".", &["rs"]).unwrap();
    let c = Cancellation::new();
    let report = access.inspect(Query::List, &c).unwrap();
    schedule(move || {
        fs::rename(&parent, &moved).unwrap();
        symlink(&moved, &parent).unwrap();
    });
    assert_eq!(access.read(&report.files[0], &c), Err(Error::Denied));
    assert!(ACTION.take().is_none());
}

#[test]
fn mounted_entry_is_rejected_before_enumeration() {
    use rustix::{
        fs::{Mode, OFlags, ResolveFlags, openat2},
        io::Errno,
    };
    // Linux procfs is a real mount. Only probe the boundary, never scan it.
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
    assert_eq!(beneath(&root, "proc").unwrap_err(), Error::Denied);
    assert_eq!(
        Discovery::open("/", "proc", &["rs"]).err(),
        Some(Error::Denied)
    );
}

fn descriptor_count() -> usize {
    fs::read_dir("/proc/self/fd").unwrap().count()
}

#[test]
fn descriptor_exhaustion_releases_partial_walk() {
    const KEY: &str = "LOUSHANG_TEST_DISCOVERY_FD_CHILD";
    if std::env::var_os(KEY).is_none() {
        let result = process::Command::new("/usr/bin/prlimit")
            .args(["--nofile=24", "--"])
            .arg(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "hosting::workspace::discovery::tests::descriptor_exhaustion_releases_partial_walk",
                "--nocapture",
            ])
            .env(KEY, "1")
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(42), "{result:?}");
        return;
    }
    let original = descriptor_count();
    let (root, access, _) = fixture();
    let c = Cancellation::new();
    let report = access.inspect(Query::List, &c).unwrap();
    assert_eq!(descriptor_count(), original + 2);
    let deep = root.path().join("src").join("d/".repeat(24));
    fs::create_dir_all(deep).unwrap();
    for _ in 0..4 {
        assert_eq!(access.inspect(Query::List, &c).err(), Some(Error::Io));
        assert_eq!(descriptor_count(), original + 2);
        let signal = c.child_token();
        let clone = signal.clone();
        schedule(move || clone.cancel());
        assert_eq!(
            access.read(&report.files[0], &signal),
            Err(Error::Cancelled)
        );
        assert_eq!(descriptor_count(), original + 2);
    }
    fs::rename(root.path().join("src/d"), root.path().join("outside")).unwrap();
    assert_eq!(
        access
            .inspect(Query::Literal("needle"), &c)
            .unwrap()
            .files()
            .len(),
        1
    );
    drop(access);
    assert_eq!(descriptor_count(), original);
    // TempDir recursively deleting a 24-level fixture can itself exhaust the
    // child's limit. Remove these empty directories from the bottom up.
    let mut dir = root.path().join("outside").join("d/".repeat(23));
    while dir != root.path() {
        fs::remove_dir(&dir).unwrap();
        assert!(dir.pop());
    }
    root.close().unwrap();
    process::exit(42)
}

#[test]
fn managed_line_read_rechecks_the_binding_and_releases_on_failure() {
    use crate::hosting::WorkspaceRoots;
    for fault in ["cancel", "revoke", "root", "private"] {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        let state = temp.path().join("state");
        fs::create_dir(&project).unwrap();
        fs::create_dir(&state).unwrap();
        fs::set_permissions(&state, fs::Permissions::from_mode(0o700)).unwrap();
        fs::write(project.join("lib.rs"), "needle").unwrap();
        let roots = WorkspaceRoots::open(&project, &state, &[]).unwrap();
        let scope = roots.discovery(".", &["rs"]).unwrap();
        let stop = Cancellation::new();
        let report = scope.inspect(Query::Literal("needle"), &stop).unwrap();
        let binding = roots.clone();
        let signal = stop.clone();
        schedule(move || match fault {
            "cancel" => signal.cancel(),
            "revoke" => binding.revoke(),
            "root" => {
                fs::rename(&project, project.with_file_name("old")).unwrap();
                fs::create_dir(project).unwrap();
            }
            "private" => fs::set_permissions(state, fs::Permissions::from_mode(0o750)).unwrap(),
            _ => unreachable!(),
        });
        let hit = &report.files()[0];
        let error = scope.read_lines(hit, 1..=1, &stop).err();
        assert!(ACTION.take().is_none());
        if fault == "cancel" {
            assert_eq!(error, Some(Error::Cancelled));
            let retry = scope.read_lines(hit, 1..=1, &Cancellation::new()).unwrap();
            assert_eq!(retry.text(), "needle");
        } else {
            assert_eq!(error, Some(Error::Conflict), "{fault}");
            assert_eq!(roots.verify(), Err(Error::Conflict));
        }
        drop(scope);
        assert!(roots.try_release().is_ok());
    }
}
