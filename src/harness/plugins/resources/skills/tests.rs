use super::*;
use std::{cell::Cell, fs, sync::Arc};

thread_local! {
    pub(super) static OPEN_DIRS: Cell<usize> = const {Cell::new(0)};
    pub(super) static OPEN_PROC: Cell<usize> = const {Cell::new(0)};
    pub(super) static ITEMS: std::cell::RefCell<Vec<String>> = const {std::cell::RefCell::new(Vec::new())};
    pub(super) static OPEN_ITEMS: Cell<usize> = const {Cell::new(0)};
    pub(super) static OPEN_ROOTS: Cell<usize> = const {Cell::new(0)};
    pub(super) static READ_BYTES: Cell<usize> = const {Cell::new(0)};
    pub(super) static ITERATED: Cell<usize> = const {Cell::new(0)};
}
const RAW: &[u8] = include_bytes!("../../../../../data/skills/SKILL.md");

fn root(path: &Path) -> Root<'_> {
    Root {
        path,
        rank: Rank::User,
        required: false,
    }
}

#[test]
fn observe_only_one_item_or_byte_over_limit_and_no_later_open() {
    let temp = tempfile::tempdir().unwrap();
    let a = temp.path().join("a");
    let b = temp.path().join("b");
    fs::create_dir(&a).unwrap();
    fs::write(a.join("SKILL.md"), RAW).unwrap();
    for i in 0..20 {
        fs::write(a.join(i.to_string()), []).unwrap();
    }
    let library = Library::new().unwrap();
    for (entries, bytes, limit, items, read) in [
        (3, 10, Limit::Entries, 4, 0),
        (40, 10, Limit::Bytes, 21, 11),
    ] {
        OPEN_ROOTS.set(0);
        OPEN_ITEMS.set(0);
        READ_BYTES.set(0);
        ITERATED.set(0);
        let plan = library
            .discover(
                &[root(&a), root(&b)],
                vec![],
                Policy {
                    entries,
                    bytes,
                    ..Policy::default()
                },
                || Ok(()),
            )
            .unwrap();
        assert_eq!(plan.report().roots[0].coverage, Coverage::Incomplete(limit));
        assert_eq!(plan.report().roots[1].coverage, Coverage::Skipped);
        assert_eq!(OPEN_ROOTS.get(), 1);
        if limit == Limit::Entries {
            assert_eq!(OPEN_ITEMS.get(), 0);
        }
        assert_eq!(ITERATED.get(), items);
        assert_eq!(READ_BYTES.get(), read);
    }
}

fn pending(l: &Library, path: &Path) -> (Plan, Vec<Grant>) {
    let plan = l
        .discover(&[root(path)], vec![], Policy::default(), || Ok(()))
        .unwrap();
    let origin = &plan.report().sources[0];
    let grant = plan
        .grant(&origin.source, &origin.revision, &[Kind::Skill])
        .unwrap();
    (plan, vec![grant])
}

#[test]
fn no_frozen_files_or_bodies_held_by_abandoned_grants_old_tickets_or_reports() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("SKILL.md"), RAW).unwrap();
    let mut l = Library::new().unwrap();
    let (plan, grants) = pending(&l, temp.path());
    let bytes = Arc::downgrade(&plan.inner.inner.selected()[0].data);
    let bodies = Arc::downgrade(plan.inner.bodies[0].as_ref().unwrap());
    drop(plan);
    assert!(bytes.upgrade().is_none() && bodies.upgrade().is_none());
    drop(grants);
    let (plan, grants) = pending(&l, temp.path());
    let bytes = Arc::downgrade(&plan.inner.inner.selected()[0].data);
    let bodies = Arc::downgrade(plan.inner.bodies[0].as_ref().unwrap());
    l.replace(plan, grants, |_, _| Ok(())).unwrap();
    let ticket = l.bind(Kind::Skill, "cite-source").unwrap();
    let (plan, grants) = pending(&l, temp.path());
    let staged = Arc::downgrade(plan.inner.bodies[0].as_ref().unwrap());
    let raw = Arc::downgrade(&plan.inner.inner.selected()[0].data);
    assert!(
        l.replace(plan, grants, |phase, _| {
            assert!(bytes.upgrade().is_some() && bodies.upgrade().is_some());
            if phase == Phase::Commit {
                Err(Reject::Budget)
            } else {
                Ok(())
            }
        })
        .is_err()
    );
    assert!(staged.upgrade().is_none() && raw.upgrade().is_none());
    assert!(l.load(&ticket, Action::Preview, |_| Ok(())).is_ok());
    l.revoke();
    assert!(bytes.upgrade().is_none() && bodies.upgrade().is_none());
    assert_eq!(
        l.load(&ticket, Action::Preview, |_| panic!()).err(),
        Some(instances::Error::Stale)
    );
}

#[test]
fn mismatch_between_report_and_catalog_denies_before_callback() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("SKILL.md"), RAW).unwrap();
    let mut l = Library::new().unwrap();
    for field in 0..4 {
        let (plan, grants) = pending(&l, temp.path());
        l.replace(plan, grants, |_, _| Ok(())).unwrap();
        let t = l.bind(Kind::Skill, "cite-source").unwrap();
        let report = l.active.as_mut().unwrap();
        match field {
            0 => report.sources[0].revision.id.clear(),
            1 => report.entries[0].digest.clear(),
            2 => report.entries[0].state = State::Shadowed,
            _ => report.entries[0].route.clear(),
        }
        assert_eq!(
            l.load(&t, Action::Preview, |_| panic!()).err(),
            Some(instances::Error::Rejected(Reject::Product))
        );
    }
}

#[test]
fn selection_hash_covers_scope_coverage_and_admission() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("SKILL.md"), RAW).unwrap();
    let l = Library::new().unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for field in 0..8 {
        let (mut plan, _) = pending(&l, temp.path());
        let r = &mut plan.report;
        match field {
            0 => r.roots[0].coverage = Coverage::Incomplete(Limit::Entries),
            1 => r.policy.matches -= 1,
            2 => r.entries[0].manual_only = false,
            3 => r.entries[0].state = State::Suppressed,
            4 => r.sources[0].admit = false,
            5 => r.sources[0].dependencies.push("new".into()),
            6 => r.barrier = Some(Rank::Project(1)),
            _ => assert_eq!(r.fingerprint, fingerprint::selection(r)),
        }
        assert!(seen.insert(fingerprint::selection(r)));
    }
}

#[test]
fn overflow_checks_name_without_opening_an_item_or_a_later_root() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let l = Library::new().unwrap();
    for bytes in [b"SKILL.md".as_slice(), b"bad\n", &[0xff]] {
        let tmp = tempfile::tempdir().unwrap();
        let first = tmp.path().join("first");
        let second = tmp.path().join("second");
        let third = tmp.path().join("third");
        fs::create_dir(&first).unwrap();
        fs::create_dir(&second).unwrap();
        fs::write(first.join(".consumed"), []).unwrap();
        fs::write(second.join(OsStr::from_bytes(bytes)), RAW).unwrap();
        let roots = [root(&first), root(&second), root(&third)];
        OPEN_ROOTS.set(0);
        OPEN_ITEMS.set(0);
        READ_BYTES.set(0);
        ITERATED.set(0);
        let outcome = l.discover(
            &roots,
            vec![],
            Policy {
                entries: 1,
                ..Policy::default()
            },
            || Ok(()),
        );
        if bytes == b"SKILL.md" {
            let plan = outcome.unwrap();
            assert!(plan.report().entries.is_empty());
            assert_eq!(
                plan.report().roots[1].coverage,
                Coverage::Incomplete(Limit::Entries)
            );
            assert_eq!(plan.report().roots[2].coverage, Coverage::Skipped);
        } else {
            assert_eq!(outcome.err(), Some(Error::Root(1, Fault::Path)));
        }
        // 首根打开并完成复核，第二根仅打开一次，第三根从未打开。
        assert_eq!(OPEN_ROOTS.get(), 3);
        assert_eq!(OPEN_ITEMS.get(), 0);
        assert_eq!(ITERATED.get(), 2);
        assert_eq!(READ_BYTES.get(), 0);
    }
}

#[test]
fn revoke_alone_invalidates_an_unpublished_native_plan() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("SKILL.md"), RAW).unwrap();
    let mut l = Library::new().unwrap();
    let (plan, grants) = pending(&l, tmp.path());
    l.revoke();
    assert_eq!(
        l.replace(plan, grants, |_, _| panic!()),
        Err(instances::Error::Assembly(assembly::Error::Stale))
    );
    assert!(l.report().is_none());
}

#[test]
fn leaf_reads_only_skill_even_with_sidecars_and_scripts() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path();
    fs::write(path.join("SKILL.md"), RAW).unwrap();
    fs::write(path.join("actions.json"), b"no").unwrap();
    fs::write(path.join(".ignore"), b"!invalid").unwrap();
    fs::create_dir(path.join("scripts")).unwrap();
    fs::write(path.join("scripts/check.sh"), b"echo no").unwrap();
    READ_BYTES.set(0);
    ITEMS.with_borrow_mut(Vec::clear);
    OPEN_DIRS.set(0);
    OPEN_PROC.set(0);
    OPEN_ROOTS.set(0);
    let (plan, _) = pending(&Library::new().unwrap(), path);
    assert_eq!(OPEN_ROOTS.get(), 2);
    assert_eq!(OPEN_DIRS.get(), 2);
    assert_eq!(OPEN_PROC.get(), 1);
    ITEMS.with_borrow(|names| assert_eq!(names, &["SKILL.md", "SKILL.md"]));
    assert_eq!(plan.report().bytes_seen, RAW.len());
    assert_eq!(READ_BYTES.get(), RAW.len());
}

#[test]
fn default_roots_no_scan_before_last_approval() {
    use roots::{Check, Input, Layout};
    let tmp = tempfile::tempdir().unwrap();
    let cwd = tmp.path().join("project");
    let home = tmp.path().join("user");
    let high = cwd.join(".agents/skills");
    fs::create_dir_all(&high).unwrap();
    fs::write(high.join("SKILL.md"), RAW).unwrap();
    OPEN_ROOTS.set(0);
    let layout = Layout::resolve(
        Input {
            cwd: &cwd,
            boundary: Some(&cwd),
            user_home: &home,
            platform_home: None,
            resources: &[],
            temporary: &[],
        },
        |_| Ok(()),
    )
    .unwrap();
    assert_eq!(OPEN_ROOTS.get(), 0);
    let lib = Library::new().unwrap();
    for stage in 0..3 {
        let mut reads = 0;
        let result = layout.discover(&lib, vec![], Policy::default(), |q| {
            if let Check::Read { index, .. } = q {
                assert_eq!(reads, index);
                reads += 1;
            }
            match (stage, q) {
                (0, Check::Read { index: 3, .. })
                | (1, Check::Inspect { .. })
                | (2, Check::Legacy { .. }) => Err(Stop::Denied),
                _ => Ok(()),
            }
        });
        assert_eq!(result.err(), Some(roots::Error::Stopped(Stop::Denied)));
        assert_eq!(reads, 4);
        assert_eq!(OPEN_ROOTS.get(), 0);
        assert!(lib.report().is_none());
    }
}
