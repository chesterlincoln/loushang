use loushang::hosting::{Grant, WorkspaceRoots};
use std::fs::{self, File};
use std::io::{self, Write};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn grant() -> Vec<Grant> {
    vec![Grant {
        path: "note".into(),
        writable: false,
    }]
}

fn read(roots: &WorkspaceRoots) -> Result<String> {
    let files = roots.workspace_files(grant())?;
    let note = files.read("note")?;
    roots.verify()?;
    Ok(note)
}

fn main() -> Result<()> {
    let home = tempfile::tempdir()?;
    let state = home.path().join("state");
    let project = home.path().join("repo");
    fs::create_dir(&project)?;
    fs::write(project.join("note"), "hello")?;
    let roots = WorkspaceRoots::initialize(project, &state, &[])?;
    let result = (|| -> Result<_> {
        let lease = roots.state_dir()?;
        let handle = File::open(state)?;
        lease.confirm(&handle)?;
        read(&roots)
    })();
    roots.try_release().map_err(|(error, _)| error)?;
    assert_eq!(result?, "hello");
    writeln!(io::stdout().lock(), "已读取授权文件，未配置检查程序。")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use loushang::hosting::{Cancellation, Command, Error, Operation};
    use std::{os::unix::fs::symlink, time::Duration};

    #[test]
    fn selected_binding_never_follows_a_replacement() -> Result<()> {
        let home = tempfile::tempdir()?;
        let state = home.path().join("state");

        let open = |name: &str| -> Result<_> {
            let repo = home.path().join(name).join("repo");
            fs::create_dir_all(&repo)?;
            fs::write(repo.join("note"), name)?;
            Ok(if name == "A" {
                WorkspaceRoots::initialize(repo, &state, &[])?
            } else {
                WorkspaceRoots::open(repo, &state, &[])?
            })
        };
        let registered = [open("A")?, open("B")?];
        for slot in [1, 0, 1, 0] {
            assert_eq!(read(&registered[slot])?, ["A", "B"][slot]);
        }
        let [roots, second] = registered;
        let workspace = roots.workspace_files(grant())?;
        let repo = home.path().join("A/repo");
        fs::rename(&repo, home.path().join("old"))?;
        fs::create_dir(&repo)?;
        fs::write(repo.join("note"), "other")?;
        assert_eq!(workspace.read("note"), Err(Error::Conflict));
        assert_eq!(roots.verify(), Err(Error::Conflict));
        assert!(matches!(
            roots.workspace_files(grant()),
            Err(Error::Conflict)
        ));
        drop(workspace);
        roots.try_release().map_err(|(error, _)| error)?;
        assert_eq!(read(&second)?, "B");
        second.try_release().map_err(|(error, _)| error)?;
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
        use std::os::unix::fs::DirBuilderExt;

        let home = tempfile::tempdir()?;
        let repo = home.path().join("repo");
        let state = home.path().join("state");
        fs::create_dir(&repo)?;
        fs::write(repo.join("note"), "public")?;
        let retained = home.path().join("previous");
        let roots = if reopen {
            for dir in [&state, &retained] {
                fs::DirBuilder::new().mode(0o700).create(dir)?;
            }
            WorkspaceRoots::open(&repo, &state, &[&retained])?
        } else {
            WorkspaceRoots::initialize(&repo, &state, &[])?
        };
        let history = if reopen { &retained } else { &state }.join("history");
        fs::write(&history, "private")?;
        symlink(&history, repo.join("alias"))?;
        let alias = Grant {
            path: "alias".into(),
            writable: true,
        };
        assert!(matches!(
            roots.workspace_files(vec![alias]),
            Err(Error::Denied)
        ));
        let mut grants = grant();
        grants[0].writable = reopen;
        let mut files = roots.workspace_files(grants)?;
        assert_eq!(files.writable("note"), reopen);
        assert_eq!(files.read("note")?, "public");
        assert!(!files.can_check());
        assert!(matches!(files.plan(Operation::Check), Err(Error::Denied)));
        let command = Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: Duration::from_secs(1),
        };
        let other = roots.workspace(grant(), command)?;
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
        let lease = roots.state_dir()?;
        let (error, roots) = roots.try_release().unwrap_err();
        assert_eq!(error, Error::Busy);
        assert_eq!(files.read("note"), Err(Error::Conflict));
        drop(files);
        let (error, roots) = roots.try_release().unwrap_err();
        assert_eq!(error, Error::Busy);
        drop(lease);
        roots.try_release().map_err(|(error, _)| error)?;
        assert_eq!(fs::read(history)?, b"private");
        Ok(())
    }
}
