use loushang::{
    harness::{Binding, SessionDirectory, State},
    hosting::{Grant, WorkspaceRoots},
};
use std::{fs, os::unix::fs::DirBuilderExt, path::Path};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn register(project: &Path, state: &Path) -> Result<(WorkspaceRoots, String, Binding)> {
    fs::create_dir(project)?;
    fs::write(project.join("note"), "fixture")?;
    let roots = WorkspaceRoots::initialize(project, state, &[])?;
    let stamp = roots.registration_stamp()?;
    let files = roots.workspace_files(vec![Grant {
        path: "note".into(),
        writable: false,
    }])?;
    let binding = Binding {
        session: "draft".into(),
        product: "desk".into(),
        workspace: files.identity().into(),
        model: "lab:west:writer".into(),
    };
    Ok((roots, stamp, binding))
}

fn admit(roots: WorkspaceRoots, state: &Path, binding: &Binding) -> Result<()> {
    {
        let lease = roots.state_dir()?;
        let index = SessionDirectory::scan_checked(state, |file| lease.confirm(file).is_ok())?;
        roots.verify()?;
        let admission = index.create_first(binding, "send-7", "复核清单")?;
        roots.verify()?;
        assert_eq!(admission.session().state(), &State::Running);
    }
    roots.try_release().map_err(|(reason, _)| reason)?;
    Ok(())
}

fn confirm(roots: WorkspaceRoots, state: &Path, binding: &Binding) -> Result<()> {
    {
        let lease = roots.state_dir()?;
        let index = SessionDirectory::scan_checked(state, |file| lease.confirm(file).is_ok())?;
        let selection = index.prepare_resume(&index.summary(&binding.session)?)?;
        let view = selection.snapshot();
        assert_eq!(view.first_sequence(binding, "send-7", "复核清单"), Ok(1));
        roots.verify()?;
        assert_eq!(view.revision(), 1);
    }
    roots.try_release().map_err(|(reason, _)| reason)?;
    Ok(())
}

#[test]
fn registered_root_reopens_without_a_second_writer() -> Result<()> {
    let home = tempfile::tempdir()?;
    let project = home.path().join("project");
    let state = home.path().join("state");
    let (roots, stamp, binding) = register(&project, &state)?;
    admit(roots, &state, &binding)?;
    let roots = WorkspaceRoots::reopen(&project, &state, &[], &stamp)?;
    confirm(roots, &state, &binding)?;
    fs::rename(&state, home.path().join("original"))?;
    fs::DirBuilder::new().mode(0o700).create(&state)?;
    assert!(WorkspaceRoots::reopen(&project, &state, &[], &stamp).is_err());
    assert_eq!(fs::read_dir(state)?.count(), 0);
    Ok(())
}
