//! 一次盘点，两个执行槽，单据在驱动外保留。
mod device;
mod offline;
use device::ZONES;
pub use device::{Device, State, Zone};
use loushang::{
    agent::{self, *},
    ai::*,
};
use serde_json::json;
use std::{
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

pub struct Audit {
    cancel: Cancellation,
    device: Arc<Device>,
    model: Arc<offline::ModelStub>,
    log: Context,
    dispatched: Vec<String>,
    delivered: [bool; 2],
    started: bool,
    proposed: Option<Report>,
}

impl Audit {
    pub fn new() -> (Self, Arc<Device>) {
        let device = Arc::new(Device::new());
        let job = Self {
            cancel: Cancellation::new(),
            device: device.clone(),
            model: Arc::default(),
            log: Context::user("盘点两库"),
            dispatched: vec![],
            delivered: [false; 2],
            started: false,
            proposed: None,
        };
        (job, device)
    }
    pub fn cancellation(&self) -> Cancellation {
        self.cancel.clone()
    }
    pub fn messages(&self) -> &[Message] {
        &self.log.messages
    }
    pub fn dispatched(&self) -> &[String] {
        &self.dispatched
    }
    pub fn sent(&self) -> usize {
        self.model.0.load(Ordering::Relaxed)
    }
    pub fn proposed_exit(&self) -> Option<&Report> {
        self.proposed.as_ref()
    }

    pub async fn run(&mut self) -> Result<Report, Failure> {
        if self.started {
            return Err(Failure::Policy);
        }
        self.started = true;
        let token = self.cancellation();
        Ok(agent::run(&mut Driver(self), Limits { turns: 4, tools: 2 }, token).await)
    }

    /// 控制方只做可中断的模拟握手。若本单提前退出，不再等尚未派发的动作。
    /// 控制完成时仍须驱动原运行，直至收到报告。
    pub async fn run_with(&mut self, control: impl Future<Output = ()>) -> Result<Report, Failure> {
        let run = self.run();
        tokio::pin!(run);
        tokio::select! {
            // 已结束的单据先拒绝重入，不再轮询控制分支。
            biased;
            done = &mut run => done,
            () = control => run.await,
        }
    }

    pub fn reconcile(&self) -> Result<[State; 2], Failure> {
        if !self.started {
            return Err(Failure::Policy);
        }
        self.device.stop_all();
        let states = self.device.snapshot();
        cleared(&states)
            .then_some(states)
            .ok_or(Failure::Unresolved)
    }
}

fn cleared(states: &[State; 2]) -> bool {
    states.iter().all(|s| *s == State::Idle || s.terminal())
}

struct Driver<'a>(&'a mut Audit);

fn matches_zone(zone: Zone, call: &ToolCall) -> bool {
    call.id == zone.id() && call.name == "scan" && call.arguments == json!({"zone":zone.id()})
}

#[async_trait::async_trait]
impl Host for Driver<'_> {
    async fn prepare(&mut self, turn: u16) -> Result<Sample, Failure> {
        let job = &self.0;
        if turn == 1 {
            job.device.preparing.notify_one();
            tokio::select! {
                biased;
                _ = job.cancel.cancelled() => return Err(Failure::Cancelled),
                _ = job.device.permit.notified() => {}
            }
        }
        let model = Catalog::from_json(include_str!("../../data/lab.json"))
            .and_then(|c| c.resolve("lab/writer").cloned())
            .map_err(|_| Failure::Policy)?;
        let mut context = job.log.clone();
        context.tools.push(Tool {
            name: "scan".into(),
            description: "盘点".into(),
            parameters: json!({
                "type":"object", "required":["zone"], "additionalProperties":false,
                "properties":{"zone":{"type":"string","enum":["east","west"]}}
            }),
        });
        Ok(Sample {
            model,
            context,
            options: CallOptions {
                adapter: Some(job.model.clone()),
                ..Default::default()
            },
        })
    }

    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        let m = &mut self.0.log.messages;
        let valid = if m.len() == 1 {
            reply.calls.len() == 2
                && ZONES
                    .into_iter()
                    .zip(&reply.calls)
                    .all(|(z, c)| matches_zone(z, c))
        } else {
            reply.calls.is_empty()
        };
        if !valid {
            return Err(Failure::Policy);
        }
        m.push(reply.clone().into());
        Ok(())
    }

    async fn execute(
        &mut self,
        call: &ToolCall,
        cancel: &Cancellation,
    ) -> Result<Control, Failure> {
        let job = &mut self.0;
        let index = job.dispatched.len();
        job.dispatched.push(call.id.clone());
        let zone = *ZONES.get(index).ok_or(Failure::Policy)?;
        if !matches_zone(zone, call) {
            return Err(Failure::Policy);
        }
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        job.device.start(zone)?;
        tokio::select! {
            _ = job.device.handoff.notified() => {},
            _ = cancel.cancelled() => {},
        }
        let state = job.device.snapshot()[index];
        job.log.messages.push(Message::Tool {
            id: call.id.clone(),
            content: zone.text(state),
            failed: state == State::Stopped,
        });
        job.delivered[index] = state.terminal();
        Ok(Control::Continue)
    }
    async fn accept_input(&mut self, kind: InputKind, _: &Cancellation) -> Result<bool, Failure> {
        if kind != InputKind::Mailbox {
            return Ok(false);
        }
        let job = &mut self.0;
        let states = job.device.snapshot();
        let mut appended = false;
        for (i, z) in ZONES.into_iter().enumerate() {
            if !job.delivered[i] && states[i].terminal() {
                job.log.messages.push(Message::User(z.text(states[i])));
                job.delivered[i] = true;
                appended = true;
            }
        }
        Ok(appended)
    }
    fn pending_work(&mut self) -> Option<&mut dyn PendingWork> {
        let states = self.0.device.snapshot();
        if states
            .iter()
            .enumerate()
            .any(|(i, s)| *s != State::Idle && !self.0.delivered[i])
        {
            Some(self)
        } else {
            None
        }
    }
}

#[async_trait::async_trait]
impl PendingWork for Driver<'_> {
    async fn wait(&mut self, cancel: &Cancellation) -> Result<(), Failure> {
        let job = &self.0;
        let mut changes = job.device.states.subscribe();
        job.device.waiting.notify_one();
        let owed = changes.wait_for(|states| {
            states
                .iter()
                .enumerate()
                .any(|(i, s)| s.terminal() && !job.delivered[i])
        });
        tokio::select! {
            _ = cancel.cancelled() => Err(Failure::Cancelled),
            ready = owed => ready.map(|_| ()).map_err(|_| Failure::Unresolved),
        }
    }

    async fn settle(&mut self, proposed: &Report, _: &Cancellation) -> Result<(), Failure> {
        let job = &mut self.0;
        job.proposed = Some(proposed.clone());
        job.device.stop_all();
        let mut changes = job.device.states.subscribe();
        job.device.closing.notify_one();
        match tokio::time::timeout(Duration::from_secs(1), changes.wait_for(cleared)).await {
            Ok(Ok(_)) => Ok(()),
            _ => Err(Failure::Unresolved),
        }
    }
}
