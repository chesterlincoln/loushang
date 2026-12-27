//! 一次性标题生成和授权。只有受信宿主接触私有准备材料。
use super::*;
use loushang::{
    agent::Failure,
    ai::{CallError, Message, Part},
    harness::{
        Binding, Entry, Session,
        governance::{Interaction, Outcome, Product, Recording, Request, Run, Sampling, Turn},
        model_input::gate::{
            Assembly, Authority, Evidence, Gate, Lease, Mount, Purpose, Refusal, Site,
        },
    },
};
use serde_json::{Value, json};
use std::time::Duration;

pub(super) struct Task {
    session: Session,
    turn: Turn,
}

impl Task {
    pub(super) fn prepare(
        worker: &Worker,
        source: Source,
        lease: Lease,
        sessions: &Path,
        journal: Journal,
        sends: Arc<AtomicUsize>,
    ) -> ResultBox<(Self, Gate<Permit>)> {
        let model = ai::Catalog::from_json(include_str!("../../data/lab.json"))?
            .resolve("lab/writer")?
            .clone();
        let binding = Binding {
            session: ORIGINAL.work.into(),
            product: "headline".into(),
            workspace: "demo".into(),
            model: model.id().to_string(),
        };
        let session = Session::open(sessions, binding.clone())?;
        let permit = Permit::new(source, binding, model.clone(), journal.confirmed());
        let gate = Gate::new(worker, lease, journal, permit);
        let mut turn = Turn::new(model);
        turn.options = ai::CallOptions::with_adapter(Offline(sends));
        turn.options.max_attempts = 2;
        Ok((Self { session, turn }, gate))
    }

    pub(super) async fn run(&mut self, recording: &mut dyn Recording) -> Result<Start, Failure> {
        Run {
            session: &mut self.session,
            product: &mut Headline,
            ui: &mut Silent,
            approval_timeout: Duration::from_secs(5),
        }
        .start_recorded(ORIGINAL.phase, CHANGE, self.turn.clone(), recording)
        .await
    }
}

// 以下为一次性宿主和离线模型。授权只覆盖原会话首轮和相同正文的一次重试。
pub(super) const APPROVED: Assembly = Assembly {
    profile: [5; 32],
    mount_profile: [4; 32],
    mount: Mount {
        graph: [2; 32],
        runtime: [3; 32],
        generation: 1,
    },
};

pub(super) struct Permit {
    source: Source,
    binding: Binding,
    model: ai::Model,
    bound: Option<Evidence>,
    start: Checkpoint,
    pub(super) pending: Option<Intent>,
    pub(super) receipts: Vec<(Intent, Checkpoint)>,
}

impl Permit {
    fn new(source: Source, binding: Binding, model: ai::Model, start: Checkpoint) -> Self {
        Self {
            source,
            binding,
            model,
            start,
            bound: None,
            pending: None,
            receipts: vec![],
        }
    }

    fn current(&self) -> Evidence {
        Evidence {
            purpose: Purpose::Main,
            assembly: APPROVED,
            registration: Mount {
                graph: [2; 32],
                runtime: [3; 32],
                generation: 1,
            },
        }
    }

    fn check(&self, site: Site, input: &Projection) -> Result<(), Refusal> {
        if site.id() != SITE
            || self.bound != Some(self.current())
            || input.prepared() != approved_body()
            || input.attempt() > 2
            || usize::from(input.attempt()) != self.receipts.len() + 1
            || self.receipts.first().is_some_and(|(first, _)| {
                first.call != input.call_id() || first.logical != input.logical_digest()
            })
        {
            return Err(Refusal::Policy);
        }
        Ok(())
    }
}

impl Authority for Permit {
    fn source(&self) -> &Source {
        &self.source
    }

    fn observe(&self, sample: &Sampling<'_>) -> Result<Evidence, Refusal> {
        if sample.binding != &self.binding || sample.model != &self.model {
            return Err(Refusal::Policy);
        }
        Ok(self.current())
    }

    fn bind(&mut self, sample: Sampling<'_>, facts: Evidence) -> Result<Site, Refusal> {
        if self.bound.is_some()
            || sample.product_revision != "headline-v1"
            || (sample.begin, sample.head, sample.round) != (1, 1, 1)
        {
            return Err(Refusal::Policy);
        }
        self.bound = Some(facts);
        Site::new(SITE)
    }

    fn intent(
        &mut self,
        site: Site,
        before: Checkpoint,
        input: &Projection,
    ) -> Result<(), Refusal> {
        self.check(site, input)?;
        if self.pending.is_some()
            || before != self.receipts.last().map_or(self.start, |(_, at)| *at)
        {
            return Err(Refusal::Policy);
        }
        self.pending = Some(Intent::capture(before, input));
        Ok(())
    }

    fn confirm(&mut self, site: Site, at: Checkpoint, input: &Projection) -> Result<(), Refusal> {
        self.check(site, input)?;
        let intent = self.pending.as_ref().ok_or(Refusal::Policy)?;
        if !intent.matches(input) || at.count != u32::from(input.attempt()) {
            return Err(Refusal::Policy);
        }
        self.receipts
            .push((self.pending.take().ok_or(Refusal::Policy)?, at));
        Ok(())
    }
}

pub(super) fn approved_body() -> Vec<u8> {
    json!({"change": CHANGE}).to_string().into_bytes()
}

pub(super) fn usage() -> ai::Usage {
    ai::Usage {
        output: Some(8),
        cache_read: Some(0),
        ..Default::default()
    }
}

struct Offline(Arc<AtomicUsize>);
#[async_trait::async_trait]
impl ai::Adapter for Offline {
    fn prepare(&self, input: ai::Request<'_>) -> Result<Value, CallError> {
        match input.context.messages.as_slice() {
            [Message::User(change)] => Ok(json!({"change": change})),
            _ => Err(CallError::InvalidInput),
        }
    }

    async fn send(&self, _: &Value, out: &ai::Output) -> Result<(), CallError> {
        if self.0.fetch_add(1, Ordering::Relaxed) == 0 {
            out.report_transport(Transport::LocalFailure);
            return Err(CallError::Unavailable);
        }
        out.report_transport(Transport::Response);
        out.emit(Part::Text("修复表头遮挡内容".into())).await?;
        out.emit(Part::Usage(usage())).await?;
        out.emit(Part::End(ai::Stop::Complete)).await
    }
}

struct Headline;
#[async_trait::async_trait]
impl Product for Headline {
    fn revision(&self) -> String {
        "headline-v1".into()
    }
    fn instructions(&self) -> String {
        "生成简短的更新标题。".into()
    }
    fn tools(&self) -> Vec<ai::Tool> {
        vec![]
    }
    fn inspect(&self, _: &ai::ToolCall) -> Request {
        Request::Observed(Outcome {
            content: "无可用工具".into(),
            failed: true,
        })
    }
    async fn perform(
        &mut self,
        _: &ai::ToolCall,
        _: &str,
        _: &ai::Cancellation,
    ) -> Result<Outcome, Failure> {
        Err(Failure::Policy)
    }
}

struct Silent;
#[async_trait::async_trait]
impl Interaction for Silent {
    fn committed(&mut self, _: &Entry) {}
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        Some(false)
    }
}
