//! 单用户离线盘点。消费时复核固定主体和配置。重开时另核完整原单。
mod offline;
pub use loushang::harness::inputs::{Inbox, Queued, create_first_with_inputs};
use loushang::{
    agent::{Failure, Report},
    ai::{self, Cancellation},
    harness::{
        Action, Binding, Entry, Error, SessionDirectory,
        governance::{self, Interaction, Product, Turn},
        inputs::{Change, Checkpoint, Receipt, Request, View},
    },
};
use offline::Sink;
use std::{path::Path, sync::Arc, time::Duration};

/// 仅用于合成数据故障注入，不向客户端披露。
pub enum Event<'a> {
    Picked,
    Committed,
    Sent(&'a serde_json::Value),
}

type Save = Arc<dyn Fn(&Entry) -> Result<(), Error> + Send + Sync>;
pub struct Desk {
    save: Save,
    retired: Cancellation,
    queue: Queued,
    profile: &'static str,
}

fn allowed(request: &Request, profile: &str) -> bool {
    request.operator == "editor"
        && match &request.change {
            Change::Submit { configuration, .. } => configuration == profile,
            Change::Withdraw { .. } => true,
        }
}

impl Desk {
    pub fn start(
        root: &Path,
        profile: &'static str,
        save: impl FnOnce(&Checkpoint) -> Result<(), Error>,
    ) -> Result<Self, Error> {
        if !matches!(profile, "east" | "west") {
            return Err(Error::Invalid);
        }
        let binding = Binding {
            session: "stock".into(),
            product: "inventory".into(),
            workspace: "test".into(),
            model: "lab:west:writer".into(),
        };
        let retired = Cancellation::new();
        let revoked = retired.clone();
        let queue = create_first_with_inputs(
            &SessionDirectory::scan(root)?,
            &binding,
            "begin",
            "清点库存",
            move |request| !revoked.is_cancelled() && allowed(request, profile),
            save,
        )?;
        if queue.session().binding() != &binding {
            return Err(Error::Binding);
        }
        Ok(Self {
            queue,
            profile,
            retired,
            save: Arc::new(|_| Ok(())),
        })
    }
    pub fn save_progress(
        &mut self,
        write: impl Fn(&Entry) -> Result<(), Error> + Send + Sync + 'static,
    ) {
        self.save = Arc::new(write);
    }
    pub fn retirement(&self) -> Cancellation {
        self.retired.clone()
    }
    pub fn change(&mut self, request: Request) -> Result<Receipt, Error> {
        self.queue.change(request)
    }
    pub fn checkpoint(&self) -> &Checkpoint {
        self.queue.checkpoint()
    }
    pub async fn drive(
        self,
        turns: u16,
        cancel: Cancellation,
        observe: impl Fn(Event<'_>) + Send + Sync + 'static,
    ) -> Result<(Report, View), Failure> {
        self.drive_with(turns, cancel, observe, |_| Ok(())).await
    }
    pub async fn drive_with(
        self,
        turns: u16,
        cancel: Cancellation,
        observe: impl Fn(Event<'_>) + Send + Sync + 'static,
        collect: impl FnMut(&mut Inbox<'_>) -> Result<(), Failure> + Send,
    ) -> Result<(Report, View), Failure> {
        let sink = Sink {
            save: self.save,
            failed: false,
            retired: self.retired,
            profile: self.profile,
            observe: Arc::new(observe),
        };
        let model = ai::Catalog::from_json(include_str!("../../data/lab.json"))
            .and_then(|c| c.resolve("lab/writer").cloned())
            .map_err(|_| Failure::Policy)?;
        let mut turn = Turn::new(model);
        turn.options = ai::CallOptions::with_adapter(sink.clone());
        turn.options.cancellation = cancel;
        turn.limits.turns = turns;
        self.queue
            .drive(
                &mut Inventory,
                &mut sink.clone(),
                Duration::from_secs(1),
                turn,
                collect,
                |record| {
                    if record.turn != Some(1) || !allowed(&record.request, self.profile) {
                        return Err(Failure::Policy);
                    }
                    (sink.observe)(Event::Picked);
                    Ok(())
                },
            )
            .await
    }
}
struct Inventory;
#[async_trait::async_trait]
impl Product for Inventory {
    fn instructions(&self) -> String {
        "逐项答复盘点要求".into()
    }
    fn revision(&self) -> String {
        "inventory-v1".into()
    }
    fn tools(&self) -> Vec<ai::Tool> {
        vec![]
    }
    fn inspect(&self, _: &ai::ToolCall) -> governance::Request {
        governance::Request::Observed(governance::Outcome {
            content: "无工具".into(),
            failed: true,
        })
    }
    async fn perform(
        &mut self,
        _: &ai::ToolCall,
        _: &str,
        _: &Cancellation,
    ) -> Result<governance::Outcome, Failure> {
        Err(Failure::Policy)
    }
}
#[async_trait::async_trait]
impl Interaction for Sink {
    fn verify(&self) -> Result<(), Failure> {
        if self.failed {
            Err(Failure::Storage)
        } else if self.retired.is_cancelled() {
            Err(Failure::Policy)
        } else {
            Ok(())
        }
    }
    fn committed(&mut self, entry: &Entry) {
        if (self.save)(entry).is_err() {
            self.failed = true;
            return;
        }
        if matches!(entry.action, Action::Input(_)) {
            (self.observe)(Event::Committed);
        }
    }
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        Some(false)
    }
}
