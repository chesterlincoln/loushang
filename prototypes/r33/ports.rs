use super::{ActionAt, Actor, Point, Scope, Site, Ticket};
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
    pub actor: Actor,
    pub ticket: &'a Ticket,
    pub hook: Mutex<&'a mut ActionAt<'a>>,
}
impl Access<'_> {
    fn scope(&self) -> Result<Scope, Failure> {
        self.site.access(self.actor, self.ticket)
    }
    fn execute(&self) -> Result<(), Failure> {
        (self.scope()? == Scope::Archive)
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
    pub approve: bool,
    pub approved: bool,
}
impl Reviewer<'_> {
    fn summary(&self, item: Review<'_>) -> Option<Answer> {
        if self.permits_review(Right::Read) {
            return Some(item.open());
        }
        (!self.approve).then(|| item.refuse())
    }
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
        let Ok(scope) = self.access.scope() else {
            return false;
        };
        match right {
            Right::Preview | Right::Refuse => true,
            Right::Read => scope != Scope::RefuseOnly,
            Right::Approve => scope == Scope::Archive,
        }
    }
    async fn review(&mut self, item: Review<'_>) -> Option<Answer> {
        if !self.permits_review(Right::Preview) {
            return None;
        }
        let Some(details) = item.details() else {
            return self.summary(item);
        };
        if !self.permits_review(Right::Read) {
            return None;
        }
        let matches = details.impact.target == TARGET
            && details.tool == "archive"
            && *details.arguments == json!({});
        self.access.signal(Point::Details).ok()?;
        if self.approve && matches {
            Some(details.approve())
        } else {
            Some(item.refuse())
        }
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
        // 在同一临界区复核并提交本地投递。外部回调不能在这里运行。
        let book = self.access.site.checked()?;
        if book.access(self.access.actor, self.access.ticket)? != Scope::Archive
            || cancel.is_cancelled()
        {
            return Err(Failure::Policy);
        }
        *self.held = Some(
            self.access
                .site
                .roots
                .state_dir()
                .map_err(|_| Failure::Policy)?,
        );
        let key = call_key(self, c).ok_or(Failure::Policy)?;
        self.archive.push(CopyRecord {
            key,
            target: TARGET.to_owned(),
        });
        Ok(())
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
        self.held.take();
        Ok(Outcome {
            content: "已归档".into(),
            failed: false,
        })
    }
}
