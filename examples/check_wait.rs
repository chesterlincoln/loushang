use loushang::hosting::*;
use std::time::Duration;

// 受信宿主仅为自己的临时文件运行预定的无写入检查。
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    std::fs::write(root.path().join("task"), "example")?;
    let mut w = Workspace::open(
        root.path(),
        vec![Grant {
            path: "task".into(),
            writable: true,
        }],
        Command {
            argv: vec!["/usr/bin/sleep".into(), "2".into()],
            timeout: Duration::from_secs(5),
        },
    )?;
    let plan = w.plan(Operation::Check)?;
    println!("{}", plan.preview());
    // 产品应在这里确认审批并记录意图。
    let run = Cancellation::new();
    let check = w.start_check(plan, &run)?;
    let result =
        match tokio::time::timeout(Duration::from_millis(150), w.finish_check(&check)).await {
            Ok(result) => result,
            Err(_) => {
                println!("先结束等待，再查回原检查并请求停止");
                let pending = w.pending_check().ok_or(Error::Unknown)?;
                pending.cancel();
                w.finish_check(&pending).await
            }
        };
    match result {
        Ok(Effect::Checked { status, .. }) => println!("收尾结果 {status:?}"),
        Ok(_) => return Err(Error::Conflict.into()),
        Err(Error::Cancelled) => println!("启动前已取消"),
        Err(err) => {
            if err == Error::Unknown {
                // 仅等待原项释放，不能因此将已报的 Unknown 改判为成功。
                for delay in [50, 100, 200, 400, 800] {
                    let Some(current) = w.pending_check() else {
                        break;
                    };
                    tokio::time::sleep(Duration::from_millis(delay)).await;
                    let _ = w.finish_check(&current).await;
                }
                if w.pending_check().is_some() {
                    eprintln!(
                        "清理未确认。常驻宿主应保留工作区与原审批记录，隔离冲突操作并交由值班者继续核实"
                    );
                }
                eprintln!("未能确认结果，保留原意图，不要重做")
            }
            return Err(err.into());
        }
    }
    Ok(())
}
