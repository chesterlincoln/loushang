mod host;
use host::{Host, ProductPort, complete, run};
use loushang::harness::{custody::Custody, execution_audit::Fact};
use std::{io::Write, process::ExitCode};

async fn archive(root: &std::path::Path) -> Option<()> {
    let mut h = Host::new(root)?;
    let (book, permit) = Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).ok()?;
    let recorder = book.recorder(h.owner()?).ok()?;
    let execute = || complete(&recorder);
    let mut product = ProductPort {
        worker: Some(&execute),
        ..Default::default()
    };
    let out = run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product)
        .await
        .ok()?;
    let facts = recorder.facts().ok()?;
    (!out.failed && product.deliveries == 1 && facts.last() == Some(&Fact::Cleaned)).then_some(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    if let Ok(home) = tempfile::tempdir()
        && archive(home.path()).await.is_some()
        && home.close().is_ok()
    {
        if writeln!(
            std::io::stdout().lock(),
            "演示投递一次，原执行方已确认清理。"
        )
        .is_ok()
        {
            return ExitCode::SUCCESS;
        }
        let _ = writeln!(std::io::stderr().lock(), "演示已完成，请检查输出设备。");
    } else {
        let _ = writeln!(
            std::io::stderr().lock(),
            "演示未确认，请检查临时目录和运行环境。"
        );
    }
    ExitCode::FAILURE
}
