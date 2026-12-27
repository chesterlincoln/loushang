//! 核对目录变化后各次请求的归属。仅使用本地适配器和虚构账号。
#![forbid(unsafe_code)]
#[path = "session_switch/host.rs"]
mod host;
use host::{Account, Host, Inbox, PERSONAL, PROJECT, sample};
use loushang::ai::{CallError, ModelSource, Reply, Stop};

// 只展示已知的两条合成地址。
fn show(host: &Host, phase: &str, expected: Account) -> Result<(), CallError> {
    let model = host.model();
    let expected_protocol = if std::env::var("PROTOCOL").as_deref() == Ok("openai-responses") {
        "openai-responses"
    } else {
        "openai-completions"
    };
    if model.protocol().to_string() != expected_protocol {
        return Err(CallError::Unsupported);
    }
    let source = match (model.source(), model.base_url()) {
        (ModelSource::User, PERSONAL) => "用户",
        (ModelSource::Project, PROJECT) => "项目",
        _ => return Err(CallError::Authentication),
    };
    if host.account() != expected || model.id().to_string() != "lab:west:writer" {
        return Err(CallError::Authentication);
    }
    println!("{phase}");
    println!("模型 {}", model.id());
    println!("协议 {}", model.protocol());
    println!("来源 {source}");
    println!("模拟目标 {}", model.base_url());
    println!("虚构账号 {:?}", host.account());
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let personal = sample(PERSONAL);
    let mut host = Host::open(&personal, Account::Blue, true)?;
    let initial = host.model().clone();
    show(&host, "初次确认前", Account::Blue)?;
    let queued = host.approve("补全发布清单", None)?;
    let previous = switch_during_send(&mut host, &personal).await?;
    host.refresh(&personal, &[], Account::Blue, true)?;
    assert_eq!(host.model(), &initial);
    show(&host, "已移除项目覆盖", Account::Blue)?;
    let inbox = Inbox::default();
    assert!(matches!(
        host.start(queued, &inbox).await,
        Err(CallError::Authentication)
    ));
    assert_eq!(inbox.counts(), (0, 0, 0));
    println!("旧请求被拒，未进入准备");
    review_selected(&mut host, &personal, &previous).await
}

async fn switch_during_send(
    host: &mut Host,
    personal: &str,
) -> Result<Reply, Box<dyn std::error::Error>> {
    let old = Inbox::paused();
    let pending = host
        .start(host.approve("列出发布检查项", None)?, &old)
        .await?;
    tokio::time::timeout(std::time::Duration::from_secs(3), old.entered()).await?;
    assert_eq!(old.counts(), (1, 1, 0));

    check_project(host, personal).await?;

    // 晚到结果仍由原调用者处理，不能写入当前选择。
    old.release();
    let previous = pending.finish().await?;
    assert_eq!(previous.stop, Stop::Complete);
    assert_eq!(old.counts(), (1, 1, 1));
    assert_eq!(host.model().source(), ModelSource::Project);
    Ok(previous)
}

async fn check_project(host: &mut Host, personal: &str) -> Result<(), Box<dyn std::error::Error>> {
    let project = sample(PROJECT);
    host.refresh(personal, &[&project], Account::Blue, true)?;
    assert_eq!(host.model().source(), ModelSource::Project);
    show(host, "项目覆盖生效，旧许可已失效", Account::Blue)?;
    let target = Inbox::default();
    let check = host.approve("单独核对项目截止日期", None)?;
    let project_reply = host.start(check, &target).await?.finish().await?;
    assert_eq!(project_reply.stop, Stop::Complete);
    assert_eq!(project_reply.text, "project-confirmed");
    assert_eq!(target.counts(), (1, 1, 1));

    Ok(())
}

async fn review_selected(
    host: &mut Host,
    personal: &str,
    previous: &Reply,
) -> Result<(), Box<dyn std::error::Error>> {
    let initial = host.model().clone();
    let inbox = Inbox::default();
    host.refresh(personal, &[], Account::Gold, true)?;
    assert_eq!(host.model(), &initial);
    show(host, "换号后再次确认前", Account::Gold)?;
    // 模拟用户只选择第一段正文。不要转发完整 Reply。
    let (selected, _) = previous
        .text
        .split_once(" | ")
        .ok_or(CallError::InvalidOutput)?;
    let allowed = host.approve("复核已选检查项", Some(selected))?;
    let answer = host.start(allowed, &inbox).await?.finish().await?;
    assert_eq!(answer.stop, Stop::Complete);
    assert_eq!(inbox.counts(), (1, 1, 1));
    assert_eq!(
        inbox.received(),
        [(
            initial,
            Account::Gold,
            serde_json::json!([["assistant", "selected"], ["user", "复核已选检查项"]])
        )]
    );
    println!("内存收件器仅收到指定摘录和新问题");
    Ok(())
}
