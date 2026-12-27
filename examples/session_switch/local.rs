use super::{Account, Selection};
use loushang::ai::*;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::{
    OnceLock,
    atomic::{AtomicUsize, Ordering},
};
use tokio::sync::Notify;

type Receipt = (Model, Account, Value);

#[derive(Default)]
struct Log {
    prepares: AtomicUsize,
    sends: AtomicUsize,
    receipt: OnceLock<Receipt>,
    entered: Notify,
    resume: Notify,
}

/// 一次合成请求，一个等待者。仅供离线示例与测试。
#[derive(Clone, Default)]
pub(crate) struct Inbox {
    log: Arc<Log>,
    pause: bool,
}
impl Inbox {
    pub(crate) fn paused() -> Self {
        Self {
            pause: true,
            ..Self::default()
        }
    }
    pub(crate) async fn entered(&self) {
        self.log.entered.notified().await
    }
    pub(crate) fn release(&self) {
        self.log.resume.notify_one()
    }
    pub(crate) fn counts(&self) -> (usize, usize, usize) {
        (
            self.log.prepares.load(Ordering::SeqCst),
            self.log.sends.load(Ordering::SeqCst),
            usize::from(self.log.receipt.get().is_some()),
        )
    }
    pub(crate) fn received(&self) -> Vec<Receipt> {
        self.log.receipt.get().into_iter().cloned().collect()
    }
    #[cfg(test)]
    pub(crate) fn owners(&self) -> usize {
        Arc::strong_count(&self.log)
    }
}

pub(super) struct Local(pub(super) Arc<Selection>, pub(super) Inbox);

#[async_trait::async_trait]
impl Adapter for Local {
    fn supports_assistant_text(&self) -> bool {
        self.0.excerpts
    }
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        self.1.log.prepares.fetch_add(1, Ordering::SeqCst);
        if r.model != &self.0.model {
            return Err(CallError::Authentication);
        }
        if r.context.system.is_some() || !r.context.tools.is_empty() {
            return Err(CallError::InvalidInput);
        }
        match &r.context.messages[..] {
            [Message::User(q)] => Ok(json!([["user", q]])),
            [Message::AssistantText(s), Message::User(q)] => {
                Ok(json!([["assistant", s], ["user", q]]))
            }
            _ => Err(CallError::InvalidInput),
        }
    }
    async fn send(&self, body: &Value, out: &Output) -> Result<(), CallError> {
        self.deliver(body, out).await
    }
}

impl Local {
    async fn deliver(&self, body: &Value, out: &Output) -> Result<(), CallError> {
        let log = &self.1.log;
        log.sends.fetch_add(1, Ordering::SeqCst);
        log.entered.notify_one();
        if self.1.pause {
            log.resume.notified().await;
        }
        log.receipt
            .set((self.0.model.clone(), self.0.account, body.clone()))
            .map_err(|_| CallError::InvalidInput)?;
        out.emit(Part::Reasoning("synthetic-note".into())).await?;
        let marker = if self.0.model.source() == ModelSource::Project {
            "project-confirmed"
        } else {
            "selected | omitted"
        };
        out.emit(Part::Text(marker.into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[test]
fn wrong_model_or_unexpected_history_is_refused() {
    use super::{Host, PERSONAL, PROJECT, sample};
    let config = sample(PERSONAL);
    let mut host = Host::open(&config, Account::Blue, true).unwrap();
    let inbox = Inbox::default();
    let old = Local(host.current.clone(), inbox.clone());
    let before = host.model().clone();
    let other = sample(PROJECT);
    host.refresh(&config, &[&other], Account::Blue, true)
        .unwrap();
    let check = |model: &Model, context: &Context| {
        old.prepare(Request {
            model,
            context,
            generation: &Generation::default(),
            streaming: true,
            schema: None,
        })
    };
    let mut fresh = Context::user("new");
    assert_eq!(check(host.model(), &fresh), Err(CallError::Authentication));
    fresh.system = Some("private".into());
    assert_eq!(check(&before, &fresh), Err(CallError::InvalidInput));
    fresh.system = None;
    fresh.tools.push(Tool {
        name: "synthetic".into(),
        description: "unexpected".into(),
        parameters: serde_json::json!({"type":"object"}),
    });
    assert_eq!(check(&before, &fresh), Err(CallError::InvalidInput));
    fresh.tools.clear();
    fresh.messages.push(Message::User("extra".into()));
    assert_eq!(check(&before, &fresh), Err(CallError::InvalidInput));
    assert_eq!(inbox.counts(), (4, 0, 0));
}
