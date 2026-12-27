//! 单张库存单的内存宿主。进程内核对回执，不做持久恢复。
mod inventory;
use loushang::{agent::*, ai::*};
use serde_json::json;

#[derive(Clone, Copy)]
pub enum Plan {
    Normal,
    Lost,
    Refused,
    Cancel,
    Replay(&'static str),
}

const STOCK: [(&str, &str); 3] = [("paper", "纸有货"), ("ink", "墨缺货"), ("pen", "笔有货")];
type Receipt = (&'static str, &'static str, bool);

pub struct Ticket {
    remaining: Option<Limits>,
    proposal: Option<Reply>,
    dispatched: Vec<String>,
    warehouse: Vec<(&'static str, &'static str)>,
    receipts: Vec<Receipt>,
    answer: Option<String>,
    polls: usize,
    commits: usize,
}

impl Ticket {
    pub fn new(limits: Limits) -> Self {
        Self {
            remaining: Some(limits),
            proposal: None,
            dispatched: vec![],
            warehouse: vec![],
            receipts: vec![],
            answer: None,
            polls: 0,
            commits: 0,
        }
    }
    pub fn remaining(&self) -> Option<Limits> {
        self.remaining
    }
    pub fn proposed(&self) -> Vec<&str> {
        self.proposal
            .iter()
            .flat_map(|reply| reply.calls.iter().map(|call| call.id.as_str()))
            .collect()
    }
    pub fn dispatched(&self) -> &[String] {
        &self.dispatched
    }
    pub fn executed(&self) -> Vec<&str> {
        self.warehouse.iter().map(|(id, _)| *id).collect()
    }
    pub fn receipts(&self) -> &[Receipt] {
        &self.receipts
    }
    pub fn answer(&self) -> Option<&str> {
        self.answer.as_deref()
    }
    pub fn polls(&self) -> usize {
        self.polls
    }
    /// 进入 commit 的次数，包括因旧号或策略而拒绝的尝试。
    pub fn commits(&self) -> usize {
        self.commits
    }

    fn incomplete(&self) -> bool {
        self.proposal
            .as_ref()
            .is_some_and(|p| self.receipts.len() != p.calls.len())
    }

    pub async fn drive(&mut self, cap: u16, plan: Plan) -> Result<Report, Failure> {
        if self.incomplete() {
            return Err(Failure::Unresolved);
        }
        let left = self.remaining.take().ok_or(Failure::Unresolved)?;
        let limits = Limits {
            turns: left.turns.min(cap),
            tools: left.tools,
        };
        let cancel = Cancellation::new();
        let mut desk = Desk(self, plan);
        let report = if desk.0.answer.is_some() {
            continue_after_reply(&mut desk, limits, cancel).await
        } else {
            run(&mut desk, limits, cancel).await
        };
        // 只按这次驱动的计数扣账。收不到报告时保留 None，禁止再发。
        self.remaining = Some(Limits {
            turns: left.turns - report.turns,
            tools: left.tools - report.tools,
        });
        Ok(report)
    }

    // 查询原仓库中已有的记录，不再次下单。只处理查墨时失联的已知形状。
    pub fn reconcile(&mut self) -> Result<(), Failure> {
        if !self.incomplete() {
            return Ok(());
        }
        let Some(&("ink", text)) = self.warehouse.get(1) else {
            return Err(Failure::Unresolved);
        };
        if self.dispatched != ["paper", "ink"]
            || self.receipts.len() != 1
            || self.proposed() != ["paper", "ink", "pen"]
        {
            return Err(Failure::Unresolved);
        }
        self.receipts
            .extend([("ink", text, false), ("pen", "笔未查", true)]);
        Ok(())
    }

    fn context(&self) -> Context {
        let mut context = Context::user("查纸墨笔");
        if let Some(reply) = &self.proposal {
            context.messages.push(reply.clone().into());
            for &(id, content, failed) in &self.receipts {
                context.messages.push(Message::Tool {
                    id: id.into(),
                    content: content.into(),
                    failed,
                });
            }
        }
        context
    }

    fn verify(&self, call: &ToolCall) -> Result<(&'static str, &'static str), Failure> {
        let index = self.receipts.len();
        let Some((id, text)) = STOCK.get(index).copied() else {
            return Err(Failure::Policy);
        };
        if self.proposal.as_ref().and_then(|p| p.calls.get(index)) != Some(call)
            || call.name != "stock"
            || call.id != id
            || call.arguments != json!({"bin":index})
        {
            return Err(Failure::Policy);
        }
        Ok((id, text))
    }
}

struct Desk<'a>(&'a mut Ticket, Plan);

#[async_trait::async_trait]
impl Host for Desk<'_> {
    async fn accept_input(&mut self, _: InputKind, _: &Cancellation) -> Result<bool, Failure> {
        self.0.polls += 1;
        Ok(false)
    }

    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        let model = Catalog::from_json(include_str!("../../data/lab.json"))
            .and_then(|c| c.resolve("lab/writer").cloned())
            .map_err(|_| Failure::Policy)?;
        let mut context = match self.1 {
            Plan::Replay(_) => Context::user("查纸墨笔"),
            _ => self.0.context(),
        };
        context.tools.push(Tool {
            name: "stock".into(),
            description: "只读查询".into(),
            parameters: json!({
                "type":"object", "properties":{"bin":{"type":"integer"}},
                "required":["bin"], "additionalProperties":false
            }),
        });
        Ok(Sample {
            model,
            context,
            options: CallOptions::with_adapter(inventory::Inventory(self.1)),
        })
    }

    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        self.0.commits += 1;
        if reply.calls.is_empty() {
            self.0.answer = Some(reply.text.clone());
        } else {
            let reserved = self.0.proposed();
            if reply
                .calls
                .iter()
                .any(|call| reserved.contains(&call.id.as_str()))
            {
                return Err(Failure::Duplicate);
            }
            if self.0.proposal.is_some() {
                return Err(Failure::Policy);
            }
            self.0.proposal = Some(reply.clone());
        }
        Ok(())
    }

    async fn execute(
        &mut self,
        call: &ToolCall,
        cancel: &Cancellation,
    ) -> Result<Control, Failure> {
        self.0.dispatched.push(call.id.clone());
        let (id, text) = self.0.verify(call)?;
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        if id == "ink" && matches!(self.1, Plan::Refused) {
            self.0.receipts.push((id, "墨拒查", true));
            return Ok(Control::Continue);
        }
        self.0.warehouse.push((id, text));
        if id == "ink" && matches!(self.1, Plan::Lost) {
            return Err(Failure::Unresolved);
        }
        self.0.receipts.push((id, text, false));
        if matches!(self.1, Plan::Cancel) {
            cancel.cancel();
        }
        Ok(Control::Continue)
    }
}
