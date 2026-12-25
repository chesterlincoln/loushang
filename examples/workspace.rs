//! Run a real verification in an isolated snapshot. Requires bubblewrap.
use loushang::hosting::*;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("source.txt"), "wrong")?;
    std::fs::write(dir.path().join("expected.txt"), "fixed")?;
    let mut w = Workspace::open(
        dir.path(),
        vec![
            Grant {
                path: "source.txt".into(),
                writable: true,
            },
            Grant {
                path: "expected.txt".into(),
                writable: false,
            },
        ],
        Command {
            argv: vec![
                "/usr/bin/cmp".into(),
                "source.txt".into(),
                "expected.txt".into(),
            ],
            timeout: Duration::from_secs(5),
        },
    )?;
    for op in [
        Operation::Check,
        Operation::Write {
            path: "source.txt".into(),
            text: "fixed".into(),
        },
        Operation::Check,
    ] {
        let plan = w.plan(op)?;
        println!("{}", plan.preview());
        // An actual host must record approval and execution intent here.
        let result = w.execute(plan, &Cancellation::new()).await?;
        if let Effect::Checked { status, .. } = result {
            println!("{status:?}");
        }
    }
    Ok(())
}
