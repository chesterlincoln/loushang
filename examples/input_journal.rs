//! 离线模拟宿主排查一次回归。原调用缺少终局，核实准备记录后仍须单独查明发送结果。
//! 仅用合成输入和临时目录。真实宿主须在创建前持久化原路径、来源及授权关联，
//! 独立保管确认和可信下界。在受控阻塞任务中运行，并等待该任务结束。
use loushang::{
    ai::{Catalog, Context, Generation, Prepared, Request},
    harness::model_input::{
        Projection,
        journal::{Journal, inspect},
    },
};
use serde_json::json;
use std::{
    fs::{File, Permissions},
    os::unix::fs::PermissionsExt,
    path::Path,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let private = || {
        tempfile::Builder::new()
            .permissions(Permissions::from_mode(0o700))
            .tempdir()
    };
    let data = private()?;
    let control = private()?;
    if let Err(error) = investigate(data.path(), control.path()) {
        // 即使未收到回执也不能推断未提交。保留原件待核实，不在新目录重做。
        let _ = (data.keep(), control.keep());
        return Err(error);
    }
    Ok(())
}

fn investigate(data_root: &Path, control_root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::from_json(include_str!("../data/lab.json"))?;
    let model = catalog.resolve("lab/writer")?;
    // 模拟记录回调，重试保持两份输入相同。真实回调直接使用同次收到的两份视图。
    let capture = |call_id: &str, attempt, prompt: &str| {
        Projection::capture(
            Request {
                model,
                context: &Context::user(prompt),
                generation: &Generation::default(),
                streaming: false,
                schema: None,
            },
            Prepared {
                model: model.id(),
                call_id,
                attempt,
                body: &json!({"prompt": prompt}),
            },
        )
    };
    let question = "表格标题在窄屏下被截断，请定位根因。";
    let first = capture("locate", 1, question)?;
    let retry = capture("locate", 2, question)?;

    // 演示用常量代替宿主分配的来源和采样位置，用局部变量模拟独立保管的回执。
    let source = [1; 32];
    let site = [2; 32];
    let (floor, expected) = {
        let data = File::open(data_root)?;
        let control = File::open(control_root)?;
        let mut writer = Journal::create(source, &data, &control)?;
        let floor = writer.append(site, &first)?;
        // 模拟外层已明确允许的下一次尝试。
        let expected = writer.append(site, &retry)?;
        (floor, expected)
    };

    // 重新打开受信原目录。旧确认只供核查，不能凭查询所得的新位置自动继续。
    let data = File::open(data_root)?;
    let control = File::open(control_root)?;
    // 文件完整可见也不能证明同步已完成。若曾报告写回或介质故障，保持隔离。
    // 没有原回执时须独立查清每笔意图及处置，再决定是否能重新核准。
    let history = inspect(source, floor, &data, &control)?;
    if history.observed() != expected {
        return Err("末确认与独立回执不符，暂停核实".into());
    }
    for (at, original) in [(floor, first), (expected, retry)] {
        let snapshot = history.read(at)?;
        let input = snapshot.input();
        if snapshot.site() != site
            || input.call_id() != original.call_id()
            || input.attempt() != original.attempt()
            || input.logical() != original.logical()
            || input.prepared() != original.prepared()
        {
            return Err("原始准备与受信记录不符".into());
        }
    }
    println!("两次准备均已确认，发送结果仍未知。");
    drop(history);

    // 假设宿主已完成对账并核准新的采样。恢复原路径只保管新准备，不重发旧调用。
    let next = capture(
        "measure",
        1,
        "已测得标题宽 360px、容器宽 320px，请给出修复建议。",
    )?;
    let mut writer = Journal::resume(source, expected, &data, &control)?;
    let at = writer.append([3; 32], &next)?;
    println!("新采样的准备已确认，共 {} 批。", at.count);
    Ok(())
}
