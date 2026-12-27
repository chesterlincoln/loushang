use loushang::hosting::{Grant, WorkspaceRoots};
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let roots = WorkspaceRoots::open("repo", "state", &[])?;
    let files = roots.workspace_files(vec![Grant {
        path: "note".into(),
        writable: false,
    }])?;
    let note = files.read("note")?;
    roots.verify()?;
    // Only for the two synthetic fixtures in run.sh.
    writeln!(io::stdout(), "{note}")?;
    Ok(())
}
