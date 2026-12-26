//! A product may refuse to summarize and request a recent preview only.
use loushang::harness::context::{Item, reduction::*};
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut items = [
        Item::new("evidence", 6, "测量"),
        Item::new("claim", 2, "结论"),
        Item::new("revision", 5, "修订说明"),
    ];
    for item in &mut items[..2] {
        item.group = Some("proof".into());
    }
    let request = Request {
        items: &items,
        previous: None,
        target: 9,
        reason: "preview",
        strategy: Strategy::Recent,
        failure: FailurePolicy::Raise,
        overflow: OverflowPolicy::Raise,
    };
    match Coordinator::default()
        .run(request, &NoSummary, &Cancellation::new())
        .await?
    {
        Run::Ready(p) => {
            for i in p.kept {
                println!("预览 {}", i.content)
            }
            if !p.omitted.is_empty() {
                println!("有 {} 条未展示，核实结论前需查看原始记录", p.omitted.len());
            }
        }
        Run::Aborted => println!("取消预览"),
        _ => return Err("未生成预览".into()),
    }
    Ok(())
}
