//! 示范宿主只发起一次挂起的调用。分别限时等候发送进入与取消确认。
use super::permit::Controller;
use loushang::ai::{CallError, Cancellation, ReplyStream};
use std::time::Duration;
use tokio::{sync::Notify, time::timeout};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Unconfirmed {
    StartTimeout,
    CountMismatch,
    FinishTimeout,
    UnexpectedResult,
}

impl Unconfirmed {
    pub(super) fn message(&self) -> &'static str {
        match self {
            Unconfirmed::StartTimeout => "等待发送启动超时。",
            Unconfirmed::CountMismatch => "在途数量异常。",
            Unconfirmed::FinishTimeout => "等待取消确认超时。",
            Unconfirmed::UnexpectedResult => "取消结果异常。",
        }
    }
}

pub(super) async fn revoke(
    ready: &Notify,
    control: &Controller,
    cancel: Cancellation,
    stream: ReplyStream,
    wait: Duration,
) -> Result<(), Unconfirmed> {
    let started = timeout(wait, ready.notified()).await;
    let active = control.close();
    cancel.cancel();
    started.map_err(|_| Unconfirmed::StartTimeout)?;
    if active != 1 {
        return Err(Unconfirmed::CountMismatch);
    }
    println!("已停止新的请求借用。\n关闭时在途 {active} 个。");
    let result = timeout(wait, stream.finish())
        .await
        .map_err(|_| Unconfirmed::FinishTimeout)?;
    if !matches!(result, Err(CallError::Cancelled)) || control.close() != 0 {
        return Err(Unconfirmed::UnexpectedResult);
    }
    Ok(())
}
