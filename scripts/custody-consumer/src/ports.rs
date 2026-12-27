use super::{ActionAt, Point, Scope, Site};
use loushang::{
    agent::Failure,
    ai::{Cancellation, Tool, ToolCall},
    harness::{
        Action, Entry,
        governance::{
            Interaction, Outcome, Product, Request,
            approval::{Answer, Impact, Review, Right},
            call_key,
        },
    },
};
use serde_json::json;
use std::sync::Mutex;

const TARGET: &str = "收件箱/42";

pub(super) struct Access<'a> {
    pub site: &'a Site,
    pub hook: Mutex<&'a mut ActionAt<'a>>,
}
impl Access<'_> {
    fn scope(&self) -> Result<Scope, Failure> {
        self.site.gate.scope()
    }
    fn execute(&self) -> Result<(), Failure> {
        (self.scope()? == Scope::Execute)
            .then_some(())
            .ok_or(Failure::Policy)
    }
    fn signal(&self, point: Point) -> Result<(), Failure> {
        self.hook.lock().map_err(|_| Failure::Policy)?(point);
        Ok(())
    }
}

pub(super) struct Reviewer<'a> {
    pub access: &'a Access<'a>,
    pub answer: fn(Review<'_>) -> Option<Answer>,
    pub approved: bool,
}
#[async_trait::async_trait]
impl Interaction for Reviewer<'_> {
    fn verify(&self) -> Result<(), Failure> {
        if self.approved {
            self.access.execute()
        } else {
            self.access.scope().map(|_| ())
        }
    }
    fn text(&mut self, _: &str) {}
    fn committed(&mut self, entry: &Entry) {
        if matches!(entry.action, Action::Decide { approve: true, .. }) {
            self.approved = true;
        }
    }
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        None
    }
    fn permits_review(&self, right: Right) -> bool {
        self.access.scope().is_ok_and(|scope| scope.permits(right))
    }
    async fn review(&mut self, item: Review<'_>) -> Option<Answer> {
        let expanded = item.details().is_some();
        if !self.permits_review(if expanded {
            Right::Read
        } else {
            Right::Preview
        }) {
            return None;
        }
        let answer = (self.answer)(item);
        if expanded {
            self.access.signal(Point::Details).ok()?;
        }
        answer
    }
}

pub(super) struct CopyRecord {
    pub key: String,
    pub target: String,
}

pub(super) struct ProductPort<'a> {
    pub access: &'a Access<'a>,
    pub held: &'a mut Option<loushang::hosting::StateLease>,
    pub archive: &'a mut Vec<CopyRecord>,
}

impl ProductPort<'_> {
    fn dispatch(&mut self, c: &ToolCall, cancel: &Cancellation) -> Result<(), Failure> {
        let key = call_key(self, c).ok_or(Failure::Policy)?;
        let record = CopyRecord {
            key,
            target: TARGET.to_owned(),
        };
        let lease = self
            .access
            .site
            .roots
            .state_dir()
            .map_err(|_| Failure::Policy)?;
        self.access.site.gate.dispatch(cancel, || {
            *self.held = Some(lease);
            self.archive.push(record);
            Ok(())
        })
    }
}

#[async_trait::async_trait]
impl Product for ProductPort<'_> {
    fn instructions(&self) -> String {
        "归档一份".into()
    }
    fn revision(&self) -> String {
        "archive-v1".into()
    }
    fn tools(&self) -> Vec<Tool> {
        vec![Tool {
            name: "archive".into(),
            description: self.instructions(),
            parameters: json!({"type":"object","additionalProperties":false}),
        }]
    }
    fn inspect(&self, _: &ToolCall) -> Request {
        Request::Approval {
            summary: self.instructions(),
            version: self.revision(),
        }
    }
    fn impact(&self, c: &ToolCall, v: &str) -> Result<Option<Impact>, Failure> {
        if c.name != "archive" || c.arguments != json!({}) || v != self.revision() {
            return Err(Failure::Policy);
        }
        Ok(Some(Impact {
            action: self.instructions(),
            target: TARGET.into(),
            parameters: "保留原件".into(),
            permissions: "读条目、写入内存归档箱".into(),
            consequences: "增加一份副本，不外发".into(),
        }))
    }
    async fn perform(
        &mut self,
        c: &ToolCall,
        v: &str,
        cancel: &Cancellation,
    ) -> Result<Outcome, Failure> {
        self.impact(c, v)?;
        self.access.signal(Point::BeforeStart)?;
        self.dispatch(c, cancel)?;
        self.access.signal(Point::Started)?;
        self.access.execute()?;
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        self.held.take();
        Ok(Outcome {
            content: "已归档".into(),
            failed: false,
        })
    }
}
