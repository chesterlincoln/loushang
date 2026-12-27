use loushang::hosting::{
    Cancellation, Command, Error, Grant, Operation, Workspace, WorkspaceRoots,
};
use std::{
    fs,
    os::unix::fs::{DirBuilderExt, symlink},
    path::{Path, PathBuf},
    time::Duration,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn grant(writable: bool) -> Vec<Grant> {
    vec![Grant {
        path: "note".into(),
        writable,
    }]
}

fn read(roots: &WorkspaceRoots) -> Result<String> {
    let files = roots.workspace_files(grant(false))?;
    let note = files.read("note")?;
    roots.verify()?;
    Ok(note)
}

#[test]
fn selected_binding_never_follows_a_replacement() -> Result<()> {
    let home = tempfile::tempdir()?;
    let state = home.path().join("state");

    let a = project(home.path().join("A/repo"), "A")?;
    let b = project(home.path().join("B/repo"), "B")?;
    let roots = WorkspaceRoots::initialize(&a, &state, &[])?;
    let second = WorkspaceRoots::open(b, &state, &[])?;
    assert_eq!(read(&second)?, "B");
    assert_eq!(read(&roots)?, "A");
    replace_project(&roots, &a)?;
    roots.try_release().map_err(|(error, _)| error)?;
    assert_eq!(read(&second)?, "B");
    second.try_release().map_err(|(error, _)| error)?;
    Ok(())
}

fn project(path: PathBuf, note: &str) -> std::io::Result<PathBuf> {
    fs::create_dir_all(&path)?;
    fs::write(path.join("note"), note)?;
    Ok(path)
}

fn replace_project(roots: &WorkspaceRoots, repo: &Path) -> Result<()> {
    let workspace = roots.workspace_files(grant(false))?;
    fs::rename(repo, repo.with_file_name("old"))?;
    project(repo.to_owned(), "other")?;
    assert_eq!(workspace.read("note"), Err(Error::Conflict));
    assert_eq!(roots.verify(), Err(Error::Conflict));
    assert!(matches!(
        roots.workspace_files(grant(false)),
        Err(Error::Conflict)
    ));
    drop(workspace);
    Ok(())
}

#[test]
fn no_command_no_pending_and_no_access_after_release_request() -> Result<()> {
    file_contract(false)
}

#[test]
fn reopened_with_retained_history_honors_the_same_contract() -> Result<()> {
    file_contract(true)
}

fn file_contract(reopen: bool) -> Result<()> {
    let home = tempfile::tempdir()?;
    let repo = project(home.path().join("repo"), "public")?;
    let (roots, history) = setup_history(home.path(), &repo, reopen)?;
    let alias = Grant {
        path: "alias".into(),
        writable: true,
    };
    assert!(matches!(
        roots.workspace_files(vec![alias]),
        Err(Error::Denied)
    ));
    let mut files = roots.workspace_files(grant(reopen))?;
    assert_eq!(files.writable("note"), reopen);
    assert_eq!(files.read("note")?, "public");
    reject_checks(&roots, &mut files)?;
    release(roots, files)?;
    assert_eq!(fs::read(history)?, b"private");
    Ok(())
}

fn setup_history(home: &Path, repo: &Path, reopen: bool) -> Result<(WorkspaceRoots, PathBuf)> {
    let state = home.join("state");
    let retained = home.join("previous");
    let roots = if reopen {
        for dir in [&state, &retained] {
            fs::DirBuilder::new().mode(0o700).create(dir)?;
        }
        WorkspaceRoots::open(repo, &state, &[&retained])?
    } else {
        WorkspaceRoots::initialize(repo, &state, &[])?
    };
    let history = if reopen { &retained } else { &state }.join("history");
    fs::write(&history, "private")?;
    symlink(&history, repo.join("alias"))?;
    Ok((roots, history))
}

fn reject_checks(roots: &WorkspaceRoots, files: &mut Workspace) -> Result<()> {
    assert!(!files.can_check());
    assert!(matches!(files.plan(Operation::Check), Err(Error::Denied)));
    let command = Command {
        argv: vec!["/usr/bin/true".into()],
        timeout: Duration::from_secs(1),
    };
    let other = roots.workspace(grant(false), command)?;
    let cancelled = Cancellation::new();
    cancelled.cancel();
    assert!(matches!(
        files.start_check(other.plan(Operation::Check)?, &cancelled),
        Err(Error::Cancelled)
    ));
    let plan = other.plan(Operation::Check)?;
    drop(other);
    assert!(matches!(
        files.start_check(plan, &Cancellation::new()),
        Err(Error::Denied)
    ));
    assert!(files.pending_check().is_none());
    Ok(())
}

fn release(roots: WorkspaceRoots, files: Workspace) -> Result<()> {
    let lease = roots.state_dir()?;
    let (error, roots) = roots.try_release().unwrap_err();
    assert_eq!(error, Error::Busy);
    assert_eq!(files.read("note"), Err(Error::Conflict));
    drop(files);
    let (error, roots) = roots.try_release().unwrap_err();
    assert_eq!(error, Error::Busy);
    drop(lease);
    roots.try_release().map_err(|(error, _)| error)?;
    Ok(())
}

#[test]
fn replacing_only_retained_history_revokes_an_open_file_view() -> Result<()> {
    let home = tempfile::tempdir()?;
    let repo = project(home.path().join("repo"), "public")?;
    let previous = home.path().join("previous");
    fs::DirBuilder::new().mode(0o700).create(&previous)?;
    let roots = WorkspaceRoots::initialize(&repo, home.path().join("state"), &[&previous])?;
    let files = roots.workspace_files(grant(false))?;
    assert_eq!(files.read("note")?, "public");
    replace_and_restore(&previous, &files)?;
    assert_eq!(roots.verify(), Err(Error::Conflict));
    drop(files);
    roots.try_release().map_err(|(err, _)| err)?;
    Ok(())
}

fn replace_and_restore(previous: &Path, files: &Workspace) -> Result<()> {
    let moved = previous.with_file_name("moved");
    fs::rename(previous, &moved)?;
    fs::DirBuilder::new().mode(0o700).create(previous)?;
    assert_eq!(files.read("note"), Err(Error::Conflict));
    fs::remove_dir(previous)?;
    fs::rename(&moved, previous)?;
    Ok(())
}
