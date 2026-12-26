use loushang::harness::plugins::resources::{Action, Kind, skills::*};
use std::{ffi::OsStr, fs, os::unix::ffi::OsStrExt, path::Path};

fn root(path: &Path, rank: Rank) -> Root<'_> {
    Root {
        path,
        rank,
        required: false,
    }
}

fn check_name(name: &[u8], entries: usize) {
    let tmp = tempfile::tempdir().unwrap();
    let high = tmp.path().join("high");
    let low = tmp.path().join("low");
    fs::create_dir(&high).unwrap();
    fs::create_dir(&low).unwrap();
    fs::write(
        high.join("SKILL.md"),
        include_bytes!("../data/skills/SKILL.md"),
    )
    .unwrap();
    fs::write(low.join(OsStr::from_bytes(name)), b"").unwrap();
    let roots = [root(&high, Rank::Temporary), root(&low, Rank::User)];
    let l = Library::new().unwrap();
    let scan = l.discover(
        &roots,
        vec![],
        Policy {
            entries,
            ..Policy::default()
        },
        || Ok(()),
    );
    if let Ok(p) = &scan {
        let report = p.report();
        eprintln!(
            "entries={entries}, seen={}, high={:?}, low={:?}",
            report.entries_seen, report.entries[0].state, report.roots[1].coverage
        );
    }
    assert_eq!(scan.err(), Some(Error::Root(1, Fault::Path)));
    assert!(l.report().is_none());
}
#[test]
fn control_as_overflow_evidence() {
    check_name(b"a\nb", 1)
}
#[test]
fn non_utf8_as_overflow_evidence() {
    check_name(&[0xff], 1)
}
#[test]
fn control_inside_budget() {
    check_name(b"a\nb", 2)
}
#[test]
fn non_utf8_inside_budget() {
    check_name(&[0xff], 2)
}

#[test]
fn hard_fault_at_budget_boundary_preserves_original_ticket() {
    let tmp = tempfile::tempdir().unwrap();
    let high = tmp.path().join("high");
    let low = tmp.path().join("low");
    fs::create_dir(&high).unwrap();
    fs::create_dir(&low).unwrap();
    let file = high.join("SKILL.md");
    fs::write(&file, include_bytes!("../data/skills/SKILL.md")).unwrap();
    let roots = [root(&high, Rank::Temporary), root(&low, Rank::User)];
    let mut l = Library::new().unwrap();
    let p = l
        .discover(&roots, vec![], Policy::default(), || Ok(()))
        .unwrap();
    let source = &p.report().sources[0];
    let grant = p
        .grant(&source.source, &source.revision, &[Kind::Skill])
        .unwrap();
    l.replace(p, vec![grant], |_, _| Ok(())).unwrap();
    let ticket = l.bind(Kind::Skill, "cite-source").unwrap();
    let generation = l.generation().to_owned();
    fs::write(
        &file,
        "---\nname: cite-source\ndescription: new\n---\nchanged",
    )
    .unwrap();
    fs::write(low.join(".hidden\u{202e}"), b"").unwrap();
    let err = l
        .discover(
            &roots,
            vec![],
            Policy {
                entries: 1,
                ..Policy::default()
            },
            || Ok(()),
        )
        .err();
    assert_eq!(l.generation(), generation);
    assert_eq!(
        l.load(&ticket, Action::Preview, |_| Ok(())).unwrap().text(),
        "核对书名和页码。\n缺失的页码单独标记。\n"
    );
    assert_eq!(err, Some(Error::Root(1, Fault::Path)));
}
