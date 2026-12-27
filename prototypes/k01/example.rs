//! 将 stdout 单独保存为包，确认退出码后再使用。stderr 只显示静态检查及修订。
use loushang::harness::plugins::author::{
    Capability, Implementation, Manifest, Requirement, Resource, pack, verify,
};
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let desk = Manifest {
        id: "review".into(),
        release: 2,
        capabilities: vec![Capability {
            id: "books.lookup".into(),
            abi: 1,
            implementation: "open_note".into(),
        }],
        implementations: vec![Implementation {
            id: "open_note".into(),
            operation: "read".into(),
        }],
        dependencies: vec![Requirement {
            id: "library.index".into(),
            abi: 1,
        }],
        permissions: vec!["read".into()],
        resources: vec![Resource {
            name: "citation".into(),
            kind: "prompt".into(),
            description: "核对来源".into(),
        }],
    };
    let bundle = pack(desk, &[("citation", "按页码列出原文出处。")])?;
    let checked = verify(bundle.bytes(), Some(bundle.pin()))?;
    let pin = checked.pin();
    let mut output = io::stdout().lock();
    output.write_all(checked.bytes())?;
    output.flush()?;
    writeln!(
        io::stderr().lock(),
        "静态检查通过，未装载、未授权。{} v{} {}",
        pin.id,
        pin.release,
        pin.sha256
    )?;
    Ok(())
}
