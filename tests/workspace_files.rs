use loushang::hosting::{
    Cancellation, Command, Effect, Error, Grant, Operation, Workspace,
    discovery::{Discovery, Query},
    edit::Replacement,
};
use std::{fs, path::Path, time::Duration};

fn grant(path: &str, write: bool) -> Grant {
    Grant {
        path: path.into(),
        writable: write,
    }
}

fn command() -> Command {
    Command {
        argv: vec!["/usr/bin/true".into()],
        timeout: Duration::from_secs(2),
    }
}

const TARGET: &str = "cfg/books.toml";
const START: &str = "# 用户的未提交文字\ndays = 7\n";

fn sample() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("cfg")).unwrap();
    fs::write(d.path().join(TARGET), START).unwrap();
    fs::write(d.path().join("cfg/status.toml"), "open = true\n").unwrap();
    d
}

fn files(root: &Path, target: &str, writable: bool) -> Workspace {
    Workspace::open_files(root, vec![grant(target, writable)]).unwrap()
}

#[test]
fn search_read_without_check() {
    let d = sample();
    let c = Cancellation::new();
    let search = Discovery::open(d.path(), "cfg", &["toml"]).unwrap();
    let hits = search.inspect(Query::Literal("days = 7"), &c).unwrap();
    assert!(!hits.has_omissions());
    let [entry] = hits.files() else {
        panic!("ambiguous target")
    };
    let w = files(d.path(), entry.path(), false);
    assert!(!w.writable(entry.path()));
    assert_eq!(entry.path(), TARGET);
    assert_eq!(w.read(TARGET).unwrap(), START);
    assert_eq!(entry.locations().len(), 1);
    assert_eq!(entry.locations()[0].line, 2);
    assert_eq!(entry.locations()[0].byte, START.find("days = 7").unwrap());
    assert_eq!(
        search.read(entry, &c).unwrap(),
        w.read(entry.path()).unwrap()
    );
    assert_eq!(w.read("cfg/status.toml"), Err(Error::Denied));
    let plan = w.plan(Operation::Check);
    assert!(
        matches!(plan, Err(Error::Denied)),
        "no program requested: {plan:?}"
    );
}

#[test]
fn selection_is_explicit_and_order_independent() {
    let d = sample();
    let other = "cfg/status.toml";
    let grants = vec![grant(TARGET, true), grant(other, false)];
    let plain = Workspace::open_files(d.path(), grants.clone()).unwrap();
    let again = Workspace::open_files(d.path(), grants.iter().rev().cloned().collect()).unwrap();
    let changed =
        Workspace::open_files(d.path(), vec![grant(TARGET, false), grant(other, false)]).unwrap();
    let enabled = Workspace::open(d.path(), grants.clone(), command()).unwrap();
    let mut revised = command();
    revised.timeout = Duration::from_secs(5);
    let longer = Workspace::open(d.path(), grants, revised).unwrap();
    assert_ne!(plain.identity(), files(d.path(), TARGET, true).identity());
    assert!(!plain.can_check());
    assert!(enabled.can_check());
    assert_eq!(plain.identity(), again.identity());
    assert_eq!(plain.fingerprint().unwrap(), again.fingerprint().unwrap());
    assert_ne!(plain.identity(), enabled.identity());
    assert_ne!(plain.fingerprint().unwrap(), enabled.fingerprint().unwrap());
    assert_ne!(plain.identity(), changed.identity());
    assert_ne!(longer.identity(), enabled.identity());
    let command_plan = enabled.plan(Operation::Check).unwrap();
    assert_eq!(command_plan.fingerprint(), enabled.fingerprint().unwrap());
    for label in ["/usr/bin/true", TARGET, other, "2s"] {
        assert!(command_plan.preview().contains(label));
    }
}

#[test]
fn invalid_command_or_invalid_grants_never_downgrade() {
    let d = sample();
    let g = grant(TARGET, true);
    let attempt = |argv: Vec<String>, timeout| {
        Workspace::open(d.path(), vec![g.clone()], Command { argv, timeout }).err()
    };
    for timeout in [Duration::ZERO, Duration::from_secs(61)] {
        assert_eq!(attempt(command().argv, timeout), Some(Error::Limit));
    }
    let try_args = |args| attempt(args, Duration::from_secs(2));
    for argv in [
        vec![],
        vec!["true".into()],
        vec!["/usr/bin/dir/name".into()],
        vec!["/usr/bin/true".into(), "line\nnext".into()],
        vec!["/usr/bin/true".into(), "a\\b".into()],
    ] {
        assert_eq!(try_args(argv), Some(Error::Denied));
    }
    assert_eq!(try_args(vec!["a".repeat(4097)]), Some(Error::Limit));
    assert_eq!(try_args(vec!["a".into(); 65]), Some(Error::Limit));
    for grants in [vec![], vec![g.clone(), g.clone()]] {
        assert_eq!(
            Workspace::open_files(d.path(), grants).err(),
            Some(Error::Denied)
        );
    }
    assert_eq!(
        Workspace::open_files(d.path(), vec![g; 65]).err(),
        Some(Error::Limit)
    );
}

#[tokio::test]
async fn no_program_even_with_a_foreign_plan_or_missing_input() {
    let d = sample();
    let mut plain = files(d.path(), TARGET, true);
    let enabled = Workspace::open(d.path(), vec![grant(TARGET, true)], command()).unwrap();
    let plan = || enabled.plan(Operation::Check).unwrap();
    let (a, b, third) = (plan(), plan(), plan());
    let cancelled = Cancellation::new();
    cancelled.cancel();
    assert_eq!(
        plain.start_check(third, &cancelled).err(),
        Some(Error::Cancelled)
    );
    assert_eq!(
        plain.execute(plan(), &cancelled).await,
        Err(Error::Cancelled)
    );
    let c = Cancellation::new();
    let (large_start, large_execute) = (plan(), plan());
    fs::write(d.path().join(TARGET), vec![b'q'; 256 * 1024 + 1]).unwrap();
    assert_eq!(plain.read(TARGET), Err(Error::Limit));
    assert_eq!(
        plain.start_check(large_start, &c).err(),
        Some(Error::Denied)
    );
    assert_eq!(plain.execute(large_execute, &c).await, Err(Error::Denied));
    assert!(plain.pending_check().is_none());
    fs::remove_file(d.path().join(TARGET)).unwrap();
    assert!(plain.read(TARGET).is_err());
    assert_eq!(plain.plan(Operation::Check).err(), Some(Error::Denied));
    assert_eq!(plain.start_check(a, &c).err(), Some(Error::Denied));
    assert_eq!(plain.execute(b, &c).await, Err(Error::Denied));
    assert!(plain.pending_check().is_none());
}

#[tokio::test]
async fn approved_change_preserves_local_text_but_never_follows_a_new_version() {
    let d = sample();
    let path = d.path().join(TARGET);
    let mut w = files(d.path(), TARGET, true);
    let c = Cancellation::new();
    let mut enabled = Workspace::open(d.path(), vec![grant(TARGET, true)], command()).unwrap();
    let write = || Operation::Write {
        path: TARGET.into(),
        text: "whole".into(),
    };
    {
        let w = files(d.path(), TARGET, false);
        assert_eq!(w.plan(write()).err(), Some(Error::Denied));
        assert_eq!(w.edit_source(TARGET, &c).err(), Some(Error::Denied));
        assert_eq!(fs::read_to_string(&path).unwrap(), START);
    }
    let source = w.edit_source(TARGET, &c).unwrap();
    assert_eq!(source.text(), START);
    let byte = source.text().find('7').unwrap();
    let replacement = |text| Replacement {
        byte,
        expected: "7",
        text,
    };
    let rejected = w.plan_edit(&source, &[replacement("2")], &c).unwrap();
    let rejected_version = rejected.version().to_owned();
    drop(rejected);
    assert_eq!(fs::read_to_string(&path).unwrap(), START);
    let revised = w.plan_edit(&source, &[replacement("14")], &c).unwrap();
    assert_ne!(rejected_version, revised.version());
    let preview = revised.preview().to_owned();
    assert!(preview.contains("-days = 7") && preview.contains("+days = 14"));
    let foreign = w.plan(write()).unwrap();
    assert_eq!(enabled.execute(foreign, &c).await, Err(Error::Conflict));
    let mut again = files(d.path(), TARGET, true);
    assert_eq!(
        again.execute(w.plan(write()).unwrap(), &c).await,
        Err(Error::Conflict)
    );
    let changed = w.execute(revised, &c).await.unwrap();
    assert!(matches!(changed, Effect::Written { diff, .. } if diff == preview));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "# 用户的未提交文字\ndays = 14\n"
    );
    let late = w.plan(write()).unwrap();
    fs::write(&path, "# 其他会话\n").unwrap();
    assert_eq!(w.execute(late, &c).await, Err(Error::Conflict));
    assert_eq!(fs::read_to_string(path).unwrap(), "# 其他会话\n");
}

#[test]
fn configured_checks_still_require_their_original_input() {
    let d = sample();
    let c = Cancellation::new();
    let mut enabled = Workspace::open(d.path(), vec![grant(TARGET, true)], command()).unwrap();
    let writer = Workspace::open_files(d.path(), vec![grant(TARGET, true)]).unwrap();
    let wrong = writer
        .plan(Operation::Write {
            path: TARGET.into(),
            text: "unapproved".into(),
        })
        .unwrap();
    assert_eq!(enabled.start_check(wrong, &c).err(), Some(Error::Denied));
    let ready = enabled.plan(Operation::Check).unwrap();
    fs::write(d.path().join(TARGET), "# external\n").unwrap();
    assert_eq!(enabled.start_check(ready, &c).err(), Some(Error::Conflict));
    assert!(enabled.pending_check().is_none());
    assert_eq!(enabled.read(TARGET).unwrap(), "# external\n");
}

#[test]
fn missing_command_rejection_precedes_broken_text() {
    let d = sample();
    let w = files(d.path(), TARGET, true);
    fs::write(d.path().join(TARGET), vec![b'q'; 256 * 1024 + 1]).unwrap();
    assert_eq!(w.read(TARGET), Err(Error::Limit));
    assert_eq!(w.plan(Operation::Check).err(), Some(Error::Denied));
}

#[test]
fn a_readable_sibling_is_outside_the_project() {
    let outer = tempfile::tempdir().unwrap();
    let project = outer.path().join("project");
    fs::create_dir(&project).unwrap();
    fs::create_dir(outer.path().join("cfg")).unwrap();
    let sibling = "../cfg/a";
    let sentinel = "private fixture";
    fs::write(outer.path().join("cfg/a"), sentinel).unwrap();
    assert_eq!(fs::read_to_string(project.join(sibling)).unwrap(), sentinel);
    let decision = Workspace::open_files(&project, vec![grant(sibling, true)]).err();
    assert_eq!(
        decision,
        Some(Error::Denied),
        "denied even when the sibling exists"
    );
    assert_eq!(
        fs::read_to_string(outer.path().join("cfg/a")).unwrap(),
        sentinel
    );
}

#[test]
fn exact_file_count_and_byte_budgets_are_accepted() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let mut grants = Vec::new();
    for i in 0..64 {
        let name = format!("file{i}");
        // Sixteen full inputs and forty-eight empty ones.
        let size = if i < 16 { 256 * 1024 } else { 0 };
        fs::write(root.join(&name), vec![b'x'; size]).unwrap();
        grants.push(grant(&name, false));
    }
    let w = Workspace::open_files(root, grants.clone()).unwrap();
    assert_eq!(w.files().count(), 64);
    assert_eq!(w.read("file0").unwrap().len(), 256 * 1024);
    fs::write(root.join("file63"), "x").unwrap();
    assert_eq!(w.fingerprint(), Err(Error::Limit));
    assert_eq!(
        Workspace::open_files(root, grants).err(),
        Some(Error::Limit)
    );
}

#[test]
fn selected_name_must_refer_to_a_single_regular_file() {
    let d = sample();
    let root = d.path();
    std::os::unix::fs::symlink(TARGET, root.join("alias")).unwrap();
    let open = |name| Workspace::open_files(root, vec![grant(name, false)]).err();
    assert_eq!(open("alias"), Some(Error::Denied));
    assert_eq!(open("cfg"), Some(Error::Denied));
    fs::hard_link(root.join(TARGET), root.join("other")).unwrap();
    assert_eq!(open(TARGET), Some(Error::Denied));
    fs::remove_file(root.join("other")).unwrap();
    assert_eq!(files(root, TARGET, false).read(TARGET).unwrap(), START);
}
