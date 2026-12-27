//! 临时仓库中的调用示例。只演示本地证据复核，不验证业务交付。
#[path = "worktree_review/project.rs"]
mod project;
#[path = "worktree_review/review.rs"]
mod review;

use loushang::hosting::{Effect, Error, git::InspectError};
use project::{B, FILES, Result, fixture};
use review::{Event, Step, run};

fn cancel_requested() -> Result<bool> {
    let mut args = std::env::args_os().skip(1);
    match (args.next(), args.next()) {
        (None, None) => Ok(false),
        (Some(arg), None) if arg == "--cancel-after-write" => Ok(true),
        _ => Err("只可省略参数或指定 --cancel-after-write，未建仓。".into()),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let interrupt = cancel_requested()?;
    let dir = fixture()?;
    let h = run(&dir, |file, event, token| {
        if interrupt && (file, event) == (B, Event::Written) {
            token.cancel();
        }
    })
    .await?;
    report(&h);
    dir.close()?;
    println!("已清理临时项目。");
    if !h.steps.iter().all(Step::confirmed) {
        println!("真实宿主须核对原意图、回执和现场，再重新申请权限。");
        return Err("本次演示已停止，未自动重试或回退，未判定交付。".into());
    }
    println!("三项逐次复核相符，未执行项目检查，未判定交付。");
    Ok(())
}

fn report(h: &review::History) {
    println!("仅显示授权范围，初始提交 {}", h.initial.commit());
    for row in h.initial.statuses() {
        println!(
            "{} 暂存 {:?} 工作树 {:?}",
            row.path, row.staged, row.working
        );
    }
    for (path, step) in FILES.iter().zip(&h.steps) {
        display(path, step);
    }
    let second = &h.steps[1];
    if matches!(second.receipt, Some(Ok(Effect::Written { .. })))
        && second.stop == Some(InspectError::Workspace(Error::Cancelled))
    {
        println!("写后复核已取消，当前内容尚未核实，示例没有撤销该写入。");
        println!("在项目根目录用新样本核对写后取消的现场");
        println!("cargo test --frozen --test worktree_review observation_lost -- --exact");
    }
}

fn display(path: &str, step: &Step) {
    println!("{path} {}", step.description());
    if let Some(reason) = step.stop {
        println!("停止原因 {reason:?}");
    }
    if let Some(d) = &step.observed {
        println!(
            "HEAD 变化 {}，索引字节变化 {}",
            d.head_changed, d.index_bytes_changed
        );
        for p in &d.paths {
            println!(
                "  {} HEAD={} 暂存={} 工作树={}",
                p.path, p.head_entry_changed, p.staged_entry_changed, p.working_entry_changed
            );
            println!("    写入关联 {:?}", p.attribution);
        }
    }
}
