use loushang::harness::{Binding, Error, ForkPoint, Session, SessionDirectory, SessionSnapshot};
use std::{fs::Permissions, os::unix::fs::PermissionsExt, path::Path};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn branch(
    origin: &str,
    titles: &[&str],
    point: ForkPoint,
) -> TestResult<(SessionSnapshot, SessionSnapshot)> {
    let home = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()?;
    create_draft(home.path(), origin, titles)?;
    create_review(home.path(), origin, point)?;
    edition_snapshots(home.path())
}

fn create_draft(home: &Path, origin: &str, titles: &[&str]) -> TestResult {
    let mut draft = SessionDirectory::scan(home)?.create(Binding {
        session: origin.into(),
        product: "notes".into(),
        workspace: "library".into(),
        model: "local".into(),
    })?;
    for (revision, title) in (0..).zip(titles) {
        draft.rename(&format!("name-{revision}"), revision, title)?;
    }
    Ok(())
}

// Keep the immediate parent identical so checking only the last segment cannot suffice.
fn create_review(home: &Path, origin: &str, point: ForkPoint) -> TestResult {
    let source = SessionDirectory::scan(home)?;
    let mut parent = source.fork(&source.summary(origin)?, point, "review")?;
    parent.rename("review-title", 0, "Review")?;
    Ok(())
}

fn edition_snapshots(home: &Path) -> TestResult<(SessionSnapshot, SessionSnapshot)> {
    let reviews = SessionDirectory::scan(home)?;
    let mut child = reviews.fork(&reviews.summary("review")?, ForkPoint::Tip, "edition")?;
    let read = |session: &Session| -> TestResult<SessionSnapshot> {
        Session::inspect(home, session.binding())?.ok_or_else(|| "missing edition".into())
    };
    child.rename("first", 0, "Edition")?;
    let before = read(&child)?;
    child.rename("next", 1, "Updated edition")?;
    Ok((before, read(&child)?))
}

#[test]
fn only_local_appends_follow_the_checkpoint() -> TestResult {
    let (before, after) = branch("draft", &["A", "B"], ForkPoint::At(1))?;
    let known = before.history_checkpoint(1)?;
    let suffix = after.since_checkpoint(&known)?;
    assert_eq!(suffix.len(), 1);
    assert_eq!((suffix[0].sequence, suffix[0].op.as_str()), (2, "next"));

    // A difference beyond the copied prefix at the same original revision is invisible.
    let (same, _) = branch("draft", &["A", "C"], ForkPoint::At(1))?;
    assert!(same.since_checkpoint(&known)?.is_empty());
    Ok(())
}

#[test]
fn even_zero_local_entries_bind_the_older_segment() -> TestResult {
    let at_one = ForkPoint::At(1);
    let (original, _) = branch("draft", &["A", "B"], at_one)?;
    assert_eq!(original.ancestry().len(), 2);
    let zero = original.history_checkpoint(0)?;
    assert_eq!(original.since_checkpoint(&zero)?, original.since(0)?);
    let one = original.history_checkpoint(1)?;
    for (difference, origin, titles, point) in [
        ("content", "draft", &["X", "B"][..], at_one),
        ("source", "other", &["A", "B"], at_one),
        ("revision", "draft", &["A"], at_one),
        ("cut", "draft", &["A", "B"], ForkPoint::Before(1)),
    ] {
        let (changed, _) = branch(origin, titles, point)?;
        assert_same_parent_and_local_history(&original, &changed)?;
        for known in [&zero, &one] {
            assert_eq!(
                changed.since_checkpoint(known),
                Err(Error::Stale),
                "{difference} at local revision {}",
                known.revision()
            );
        }
    }
    Ok(())
}

fn assert_same_parent_and_local_history(
    original: &SessionSnapshot,
    changed: &SessionSnapshot,
) -> TestResult {
    assert_eq!(original.binding(), changed.binding());
    assert_eq!(original.since(0)?, changed.since(0)?);
    assert_eq!(changed.ancestry().len(), 2);
    assert!(original.ancestry()[1..] == changed.ancestry()[1..]);
    Ok(())
}
