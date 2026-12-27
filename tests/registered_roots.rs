use loushang::hosting::{Error, WorkspaceRoots};
use std::{fs, os::unix::fs::DirBuilderExt, path::Path};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn mkdir(path: &Path) -> std::io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
}

fn create_directories(paths: &[&Path]) -> std::io::Result<()> {
    paths.iter().try_for_each(|path| mkdir(path))
}

fn register(project: &Path, state: &Path) -> std::result::Result<String, Error> {
    WorkspaceRoots::open(project, state, &[])?.registration_stamp()
}

#[test]
fn same_name_different_registration() -> Result<()> {
    let home = tempfile::tempdir()?;
    let a = home.path().join("a/repo");
    let b = home.path().join("b/repo");
    let private = home.path().join("private");
    create_directories(&[&a, &b, &private])?;
    let first = register(&a, &private)?;
    let second = register(&b, &private)?;
    assert_ne!(first, second);
    for (project, expected, wrong) in [(&a, &first, &second), (&b, &second, &first)] {
        fs::write(project.join("added"), "normal project change")?;
        let roots = WorkspaceRoots::reopen(project, &private, &[], expected)?;
        assert_eq!(roots.project_path()?, project);
        roots.revoke();
        assert_eq!(roots.registration_stamp(), Err(Error::Conflict));
        assert!(matches!(
            WorkspaceRoots::reopen(project, &private, &[], wrong),
            Err(Error::Conflict)
        ));
    }
    Ok(())
}

#[test]
fn all_private_locations_matter_but_not_their_listing_order() -> Result<()> {
    let home = tempfile::tempdir()?;
    let [repo, active, old, older] =
        ["repo", "active", "old", "older"].map(|s| home.path().join(s));
    create_directories(&[&repo, &active, &old, &older])?;
    let stamp = release_with_history(&repo, &active, &[&old, &older])?;
    let check = |state: &Path, other: &[&Path]| WorkspaceRoots::reopen(&repo, state, other, &stamp);
    check(&active, &[&older, &old])?;
    assert!(matches!(check(&active, &[&old]), Err(Error::Conflict)));
    assert!(matches!(
        check(&old, &[&active, &older]),
        Err(Error::Conflict)
    ));
    for item in [&old, &active] {
        check_replacement(item, || check(&active, &[&old, &older]))?;
    }
    Ok(())
}

fn check_replacement(
    item: &Path,
    open: impl Fn() -> std::result::Result<WorkspaceRoots, Error>,
) -> Result<()> {
    let saved = item.with_extension("saved");
    fs::rename(item, &saved)?;
    assert!(matches!(open(), Err(Error::Denied)));
    assert!(!item.exists());
    mkdir(item)?;
    assert!(matches!(open(), Err(Error::Conflict)));
    fs::remove_dir(item)?;
    fs::rename(saved, item)?;
    Ok(())
}

#[test]
fn private_record_is_exact_and_accepts_non_utf8_project_paths() -> Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let home = tempfile::tempdir()?;
    let project = home
        .path()
        .join(std::ffi::OsStr::from_bytes(b"project-\xff"));
    let state = home.path().join("state");
    create_directories(&[&project, &state])?;
    let stamp = register(&project, &state)?;
    assert!(stamp.starts_with("roots-v1:") && stamp.len() < 128);
    let stale = stamp.replacen("roots-v1", "roots-v2", 1);
    for invalid in ["", &stale, &stamp[..stamp.len() - 1]] {
        assert!(matches!(
            WorkspaceRoots::reopen(&project, &state, &[], invalid),
            Err(Error::Conflict)
        ));
    }
    let owner = WorkspaceRoots::reopen(&project, &state, &[], &stamp)?;
    assert_eq!(owner.project_path()?, project);
    Ok(())
}

fn release_with_history(repo: &Path, active: &Path, retained: &[&Path]) -> Result<String> {
    let roots = WorkspaceRoots::open(repo, active, retained)?;
    let stamp = roots.registration_stamp()?;
    fs::write(active.join("history"), "keep")?;
    roots.try_release().map_err(|(reason, _)| reason)?;
    assert_eq!(fs::read(active.join("history"))?, b"keep");
    Ok(stamp)
}
