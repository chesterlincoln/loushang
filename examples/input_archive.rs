//! 离线核对一次修复任务的三次准备。用两个内存集合模拟分开保管的批次和可信位置。
//! 正式宿主还要独立校验授权、持久化并确认。这里没有网络发送或终局记录。
use loushang::{
    ai::{Catalog, Context, Generation, Message, Prepared, Request},
    harness::model_input::{Projection, archive::Archive},
};
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::from_json(include_str!("../data/lab.json"))?;
    let model = catalog.resolve("lab/writer")?;
    let question = "标题在窄屏下换行，应该如何修复？";
    let mut history = Context::user(question);
    // 合成同一次记录回调中的两份视图。重试仅改变准备值。
    let capture = |context: &Context, call_id: &str, attempt, result: Option<&str>| {
        Projection::capture(
            Request {
                model,
                context,
                generation: &Generation::default(),
                streaming: false,
                schema: None,
            },
            Prepared {
                model: model.id(),
                call_id,
                attempt,
                body: &json!({"prompt": question, "measurement": result, "try": attempt}),
            },
        )
    };
    let first = capture(&history, "inspect", 1, None)?;
    let retry = capture(&history, "inspect", 2, None)?;
    let report = "浏览器测量结果：标题宽 360px，容器宽 320px。";
    history.messages.push(Message::User(report.into()));
    let follow_up = capture(&history, "suggest", 1, Some(report))?;

    // 示例中的常量由宿主分配，跨分支换来源，跨采样换位置。
    let source = [1; 32];
    let mut writer = Archive::new(source)?;
    let mut batches = Vec::new();
    let mut trusted = Vec::new();
    for (site, input) in [([2; 32], first), ([2; 32], retry), ([3; 32], follow_up)] {
        let at = writer.append(site, &input)?;
        batches.push(writer.batch(at)?.to_vec());
        trusted.push((
            at,
            site,
            input.call_id().to_owned(),
            input.attempt(),
            input.logical_digest(),
            input.prepared_digest(),
        ));
    }
    drop(writer);

    // 仅从原来源、独立确认的位置和精确前缀冷读，逐次核对身份和两份摘要。
    // 这里逐批重开是为了演示核对旧确认。常规查询只按可信末位置恢复一次，再按位置读取。
    for (at, site, call, attempt, logical, prepared) in trusted {
        let prefix = batches.iter().take(at.count as usize).map(Vec::as_slice);
        let reader = Archive::restore(source, at, prefix)?;
        let snapshot = reader.read(at)?;
        let input = snapshot.input();
        if snapshot.site() != site
            || input.call_id() != call
            || input.attempt() != attempt
            || input.logical_digest() != logical
            || input.prepared_digest() != prepared
        {
            return Err("准备记录核对失败".into());
        }
        println!("第 {} 批（尝试 {}）身份和两份摘要均吻合", at.count, attempt);
    }
    Ok(())
}
