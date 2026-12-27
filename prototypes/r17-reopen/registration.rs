use loushang::hosting::{Error, WorkspaceRoots};
use std::{fs, os::unix::fs::DirBuilderExt, path::Path};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn mkdir(path: &Path) -> std::io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
}

#[test]
fn same_name_different_registration() -> Result<()> {
    let home = tempfile::tempdir()?;
    let a = home.path().join("a/repo");
    let b = home.path().join("b/repo");
    let private = home.path().join("private");
    for dir in [&a, &b, &private] {
        mkdir(dir)?;
    }
    let first = WorkspaceRoots::open(&a, &private, &[])?.registration_stamp()?;
    let second = WorkspaceRoots::open(&b, &private, &[])?.registration_stamp()?;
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
    for path in [&repo, &active, &old, &older] {
        mkdir(path)?;
    }
    let roots = WorkspaceRoots::open(&repo, &active, &[&old, &older])?;
    let stamp = roots.registration_stamp()?;
    fs::write(active.join("history"), "keep")?;
    roots.try_release().map_err(|(reason, _)| reason)?;
    assert_eq!(fs::read(active.join("history"))?, b"keep");
    let check = |state: &Path, other: &[&Path]| WorkspaceRoots::reopen(&repo, state, other, &stamp);
    check(&active, &[&older, &old])?;
    assert!(matches!(check(&active, &[&old]), Err(Error::Conflict)));
    assert!(matches!(
        check(&old, &[&active, &older]),
        Err(Error::Conflict)
    ));
    for item in [&old, &active] {
        fs::rename(item, item.with_extension("saved"))?;
        assert!(matches!(
            check(&active, &[&old, &older]),
            Err(Error::Denied)
        ));
        assert!(!item.exists());
        mkdir(item)?;
        assert!(matches!(
            check(&active, &[&old, &older]),
            Err(Error::Conflict)
        ));
        fs::remove_dir(item)?;
        fs::rename(item.with_extension("saved"), item)?;
    }
    Ok(())
}
