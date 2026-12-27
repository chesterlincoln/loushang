//! A trusted, read-only host with an existing history area and an active directory.
use loushang::hosting::{Command, Grant, WorkspaceRoots};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
    time::Duration,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn read_sample(roots: &WorkspaceRoots, active: &Path) -> Result<()> {
    let lease = roots.state_dir()?;
    let directory = File::open(active)?;
    lease.confirm(&directory)?;
    let workspace = roots.workspace(
        vec![Grant {
            path: "note.txt".into(),
            writable: false,
        }],
        Command {
            argv: vec!["/usr/bin/test".into(), "-s".into(), "note.txt".into()],
            timeout: Duration::from_secs(1),
        },
    )?;
    let note = workspace.read("note.txt")?;
    roots.verify()?;
    writeln!(io::stdout().lock(), "项目样本共 {} 字节。", note.len())?;
    Ok(())
}

fn main() -> Result<()> {
    let local = tempfile::tempdir()?;
    let project = local.path().join("project");
    let active = local.path().join("sessions");
    let history = local.path().join("history");
    fs::create_dir(&project)?;
    fs::write(project.join("note.txt"), "hello")?;
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o700).create(&history)?;
    let retained = [history.as_path()];
    let visit = |roots: WorkspaceRoots| -> Result<()> {
        let outcome = read_sample(&roots, &active);
        // No checks are started. Host handles and the lease are already dropped.
        roots.try_release().map_err(|(error, _)| error)?;
        outcome
    };
    visit(WorkspaceRoots::initialize(&project, &active, &retained)?)?;
    visit(WorkspaceRoots::open(&project, &active, &retained)?)
}
