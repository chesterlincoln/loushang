#![forbid(unsafe_code)]
//! 单次只读盘点的受控宿主。每次 open 都有独立的执行端口和历史。
#[path = "offline.rs"]
mod offline;
use loushang::{agent::*, ai::*};
use serde_json::json;
use std::{
    io::ErrorKind,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::sync::oneshot::{Receiver, Sender, channel};

/// 设备确认已回收时提供读数或业务失败。通道失联不产生此值。
pub type Reading = Result<u16, ErrorKind>;
type Ticket = (Cancellation, Sender<Reading>);
/// 测试端口，只交给受信任的离线设备和存储替身。
pub struct Equipment {
    pub started: Receiver<Ticket>,
    pub write: Sender<Result<(), Failure>>,
    pub settling: Receiver<()>,
    pub deadline: Sender<()>,
}
pub struct Desk {
    stream: Option<bool>,
    history: Context,
    sent: Arc<AtomicUsize>,
    start: Option<Sender<Ticket>>,
    write: Receiver<Result<(), Failure>>,
    pending: Option<Receiver<Reading>>,
    settling: Option<Sender<()>>,
    deadline: Receiver<()>,
    proposed: Option<Report>,
    diagnostic: Option<Reading>,
}
impl Desk {
    pub fn open() -> (Self, Equipment) {
        let mut history = Context::user("count");
        history.tools.push(Tool {
            name: "scan".into(),
            description: "count inventory".into(),
            parameters: json!({"type":"object","additionalProperties":false}),
        });
        let (start, started) = channel();
        let (write, written) = channel();
        let (notify, settling) = channel();
        let (deadline, bound) = channel();
        (
            Self {
                stream: offline::stream_mode(),
                history,
                sent: Arc::default(),
                start: Some(start),
                write: written,
                pending: None,
                settling: Some(notify),
                deadline: bound,
                proposed: None,
                diagnostic: None,
            },
            Equipment {
                started,
                write,
                settling,
                deadline,
            },
        )
    }
    pub fn invalid_mode(&self) -> bool {
        self.stream.is_none()
    }
    pub fn history(&self) -> &[Message] {
        &self.history.messages
    }
    pub fn proposal(&self) -> Option<&Report> {
        self.proposed.as_ref()
    }
    /// 离线发送次数、已提交助手数、已占用执行槽数。
    pub fn counts(&self) -> (usize, usize, usize) {
        (
            self.sent.load(Ordering::Relaxed),
            self.history()
                .iter()
                .filter(|m| matches!(m, Message::Assistant(_)))
                .count(),
            usize::from(self.start.is_none()),
        )
    }
    fn record(&mut self, value: Reading) {
        self.diagnostic = Some(value);
        self.pending = None;
    }
    /// 只读原设备凭据，不投递消息，不重试动作。
    pub fn reconcile(&mut self) -> Result<Reading, Failure> {
        if let Some(rx) = &mut self.pending {
            let value = rx.try_recv().map_err(|_| Failure::Unresolved)?;
            self.record(value);
        }
        self.diagnostic.ok_or(Failure::Unresolved)
    }
    async fn close(&mut self, report: &Report) -> Result<(), Failure> {
        let notify = self.settling.take().ok_or(Failure::Unresolved)?;
        self.proposed = Some(report.clone());
        let _ = notify.send(());
        let rx = self.pending.as_mut().ok_or(Failure::Unresolved)?;
        let value = tokio::select! {
            biased;
            received = rx => received.map_err(|_| Failure::Unresolved)?,
            _ = &mut self.deadline => return Err(Failure::Unresolved),
            _ = tokio::time::sleep(Duration::from_secs(3)) => return Err(Failure::Unresolved),
        };
        self.record(value);
        Ok(())
    }
    fn checked(&self) -> Result<Sample, Failure> {
        if self.history().len() != 1 {
            return Err(Failure::Policy);
        }
        offline::prepare(
            self.history.clone(),
            self.sent.clone(),
            self.stream.ok_or(Failure::Policy)?,
        )
    }
    fn append(&mut self, r: &Reply) -> Result<(), Failure> {
        if self.history().len() != 1 {
            return Err(Failure::Duplicate);
        }
        let [call] = r.calls.as_slice() else {
            return Err(Failure::Policy);
        };
        if call.name != "scan" || call.id != "slot" || call.arguments != json!({}) {
            return Err(Failure::Policy);
        }
        self.history.messages.push(r.clone().into());
        Ok(())
    }
    fn launch(&mut self, call: &ToolCall, stop: &Cancellation) -> Result<(), Failure> {
        if stop.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        if !matches!(self.history().last(), Some(Message::Assistant(r))
            if r.calls == std::slice::from_ref(call))
        {
            return Err(Failure::Policy);
        }
        let start = self.start.take().ok_or(Failure::Duplicate)?;
        let (terminal, rx) = channel();
        self.pending = Some(rx);
        start
            .send((stop.child_token(), terminal))
            .map_err(|_| Failure::Unresolved)
    }
    async fn perform(&mut self, call: &ToolCall, stop: &Cancellation) -> Result<Control, Failure> {
        self.launch(call, stop)?;
        tokio::time::timeout(Duration::from_secs(3), &mut self.write)
            .await
            .map_err(|_| Failure::Unresolved)?
            .map_err(|_| Failure::Unresolved)??;
        self.history.messages.push(Message::Tool {
            id: call.id.clone(),
            content: "running".into(),
            failed: false,
        });
        Ok(Control::Continue)
    }
}

#[async_trait::async_trait]
impl Host for Desk {
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        self.checked()
    }
    async fn commit(&mut self, r: &Reply) -> Result<(), Failure> {
        self.append(r)
    }
    async fn execute(&mut self, c: &ToolCall, stop: &Cancellation) -> Result<Control, Failure> {
        self.perform(c, stop).await
    }
    fn pending_work(&mut self) -> Option<&mut dyn PendingWork> {
        self.pending.as_ref()?;
        Some(self)
    }
}
#[async_trait::async_trait]
impl PendingWork for Desk {
    async fn wait(&mut self, _: &Cancellation) -> Result<(), Failure> {
        Err(Failure::Unresolved)
    }
    async fn settle(&mut self, r: &Report, _: &Cancellation) -> Result<(), Failure> {
        self.close(r).await
    }
}
