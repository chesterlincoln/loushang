use super::{Edition, Next, Reviewer, offline::Offline};
use loushang::{
    agent::{Control, Failure, Host, Sample},
    ai::*,
};
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Default)]
pub(super) struct Session {
    pub history: Vec<Message>,
    pub record: Option<Edition>,
    prepares: usize,
    #[cfg(test)]
    pub snapshots: Vec<Context>,
    #[cfg(test)]
    pub hold: Option<tokio::sync::oneshot::Sender<()>>,
    sends: Arc<AtomicUsize>,
    fixture: Reviewer,
}

impl Session {
    pub fn review(fixture: Reviewer) -> Self {
        Self {
            fixture,
            ..Self::default()
        }
    }
    pub fn counts(&self) -> (usize, usize) {
        (self.prepares, self.sends.load(Ordering::Relaxed))
    }
}

#[derive(Clone, Copy)]
pub(super) enum Task {
    Save(Edition),
    Compare(Edition),
}

pub(super) struct Worker<'a> {
    pub task: Task,
    pub session: &'a mut Session,
}

impl Worker<'_> {
    fn command(&self) -> (&'static str, &'static str) {
        match self.task {
            Task::Save(_) => ("save", "保存本次核准的公告"),
            Task::Compare(_) => ("hours", "只读核对周一开馆时间"),
        }
    }

    // 文本答复本身不证明工具已落地，旧版保存记录也不能给新版放行。
    pub fn successor(&self) -> Next {
        match (self.task, self.session.record) {
            (Task::Save(v), Some(saved)) if v == saved => {
                if v.version == 1 {
                    Next::Check
                } else {
                    Next::Finished
                }
            }
            (Task::Compare(v), Some(c)) if c.version == v.version => {
                if c.hour == v.hour {
                    Next::Finished
                } else {
                    Next::Revise
                }
            }
            _ => Next::Blocked,
        }
    }

    fn admitted(&self, call: &ToolCall) -> bool {
        call.name == self.command().0
            && call.arguments == json!({})
            && matches!(self.session.history.last(), Some(Message::User(_)))
    }

    fn apply(&mut self) -> String {
        let (record, text) = match self.task {
            Task::Save(draft) => (draft, format!("已保存第{}版，内部排期", draft.version)),
            Task::Compare(draft) => (
                Edition {
                    version: draft.version,
                    hour: 10,
                },
                "值班表周一10点，内部核对".into(),
            ),
        };
        self.session.record = Some(record);
        text
    }
}

#[async_trait::async_trait]
impl Host for Worker<'_> {
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        let model = Catalog::from_json(include_str!("../../../data/lab.json"))
            .and_then(|c| c.resolve("lab/writer").cloned())
            .map_err(|_| Failure::Policy)?;
        let (name, description) = self.command();
        let context = Context {
            system: Some(description.into()),
            messages: self.session.history.clone(),
            tools: vec![Tool {
                name: name.into(),
                description: description.into(),
                parameters: json!({"type":"object","additionalProperties":false}),
            }],
        };
        self.session.prepares += 1;
        #[cfg(test)]
        {
            self.session.snapshots.push(context.clone());
            if let Some(entered) = self.session.hold.take() {
                // 测试只在已准备且未出站的确定位置丢弃驱动。
                entered.send(()).map_err(|_| Failure::Unresolved)?;
                std::future::pending::<()>().await;
            }
        }
        Ok(Sample {
            model,
            context,
            options: CallOptions::with_adapter(Offline(
                self.session.sends.clone(),
                self.session.fixture,
            )),
        })
    }

    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        match reply.calls.as_slice() {
            [] => (),
            [call] if self.admitted(call) => (),
            _ => return Err(Failure::Policy),
        }
        self.session.history.push(reply.clone().into());
        Ok(())
    }

    async fn execute(
        &mut self,
        call: &ToolCall,
        cancel: &Cancellation,
    ) -> Result<Control, Failure> {
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        let Some(Message::Assistant(reply)) = self.session.history.last() else {
            return Err(Failure::Policy);
        };
        if reply.calls.as_slice() != std::slice::from_ref(call) {
            return Err(Failure::Policy);
        }
        let content = self.apply();
        self.session.history.push(Message::Tool {
            id: call.id.clone(),
            content,
            failed: false,
        });
        Ok(Control::Continue)
    }
}
