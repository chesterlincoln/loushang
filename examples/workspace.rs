//! A fake command compares the two authorized files. No host process or disk I/O.
use loushang::hosting::*;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Error> {
    let mut w = Workspace::memory(
        vec![
            (
                Grant {
                    path: "source.txt".into(),
                    writable: true,
                },
                "wrong".into(),
            ),
            (
                Grant {
                    path: "expected.txt".into(),
                    writable: false,
                },
                "fixed".into(),
            ),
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
