//! 仅供这个单任务离线下游使用。第一笔读数在宿主端等待放行。
mod inbox;
use crate::{Mode, Notebook, Probe};
pub use inbox::{Inbox, Item, Stage};
use loushang::{agent::*, ai::*};
use serde_json::{Value, json};
use std::sync::Mutex;
use tokio::sync::Notify;

pub const LIMIT: Limits = Limits { turns: 3, tools: 2 };

#[derive(Default)]
pub struct Gate {
    pub inbox: Mutex<Inbox>,
    pub entered: Notify,
    pub release: Notify,
}

/// 长文本放在提案前或最后答复中，供快慢游标核对。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Detail {
    Brief,
    Proposal,
    Answer,
}

pub struct Desk<'a> {
    gate: &'a Gate,
    io: Probe,
    pub log: Context,
    pub reads: usize,
    pub polls: Vec<InputKind>,
    pub detail: Detail,
}

impl<'a> Desk<'a> {
    pub fn new(gate: &'a Gate) -> Self {
        Self {
            gate,
            io: Probe::new(Mode::Open),
            log: Context::user("查库存"),
            reads: 0,
            polls: vec![],
            detail: Detail::Brief,
        }
    }

    fn book(&mut self) -> Notebook<'_> {
        Notebook {
            log: &mut self.log,
            io: &mut self.io,
        }
    }

    fn verify(&self, call: &ToolCall) -> Result<u16, Failure> {
        let query = self
            .log
            .messages
            .iter()
            .rev()
            .find_map(|m| match m {
                Message::Assistant(reply) => Some(reply),
                _ => None,
            })
            .ok_or(Failure::Unresolved)?;
        if query.calls.get(self.reads) != Some(call) || call.name != "stock" {
            return Err(Failure::Policy);
        }
        match call.arguments["zone"].as_str() {
            Some("东库") => Ok(3),
            Some("西库") => Ok(4),
            _ => Err(Failure::Policy),
        }
    }
}

#[async_trait::async_trait]
impl Host for Desk<'_> {
    async fn accept_input(&mut self, kind: InputKind, _: &Cancellation) -> Result<bool, Failure> {
        self.polls.push(kind);
        self.gate
            .inbox
            .try_lock()
            .map_err(|_| Failure::Storage)?
            .deliver(kind, &mut self.log.messages)
    }

    async fn prepare(&mut self, turn: u16) -> Result<Sample, Failure> {
        let mut sample = self.book().prepare(turn).await?;
        let [stock] = sample.context.tools.as_mut_slice() else {
            return Err(Failure::Policy);
        };
        stock.parameters = json!({
            "type":"object", "properties":{"zone":{"type":"string","enum":["东库","西库"]}},
            "required":["zone"],"additionalProperties":false
        });
        sample.options.adapter = Some(std::sync::Arc::new(Stock {
            detail: self.detail,
        }));
        Ok(sample)
    }

    fn admit_sample(&mut self) -> Result<(), Failure> {
        self.book().admit_sample()
    }

    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        self.book().commit(reply).await
    }

    async fn execute(
        &mut self,
        call: &ToolCall,
        cancel: &Cancellation,
    ) -> Result<Control, Failure> {
        if self.reads == 0 {
            self.gate.entered.notify_one();
            tokio::select! {
                _=cancel.cancelled()=>return Err(Failure::Cancelled),
                _=self.gate.release.notified()=>{}
            }
        }
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        let count = self.verify(call)?;
        self.log.messages.push(Message::Tool {
            id: call.id.clone(),
            content: count.to_string(),
            failed: false,
        });
        self.reads += 1;
        Ok(Control::Continue)
    }
}

struct Stock {
    detail: Detail,
}

fn total(messages: &[Message]) -> Result<u16, CallError> {
    let mut readings = messages.iter().filter_map(|m| match m {
        Message::Tool {
            content,
            failed: false,
            ..
        } => Some(content),
        _ => None,
    });
    let mut read = || {
        readings
            .next()
            .and_then(|n| n.parse::<u16>().ok())
            .ok_or(CallError::InvalidInput)
    };
    read()?.checked_add(read()?).ok_or(CallError::InvalidInput)
}

async fn preview(out: &Output, text: &str) -> Result<(), CallError> {
    for c in text.chars() {
        out.emit(Part::Text(c.to_string())).await?;
    }
    Ok(())
}

#[async_trait::async_trait]
impl Adapter for Stock {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        let m = &r.context.messages;
        let requests: Vec<_> = m
            .iter()
            .filter_map(|m| match m {
                Message::User(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        if m.len() == requests.len() {
            return match requests.as_slice() {
                ["查库存"] | ["查库存", "已复核"] => Ok(Value::Null),
                _ => Err(CallError::InvalidInput),
            };
        }
        answer(&requests, m)
    }

    async fn send(&self, data: &Value, out: &Output) -> Result<(), CallError> {
        if let Some(text) = data.as_str() {
            if self.detail == Detail::Answer {
                preview(out,"盘点按库区进行。东库与西库的查询结果均已记入消息簿，合计以本次两笔读数为准。库存仅供参考，未预留商品。如需发货，请另行核对可售数量与订单状态。").await?;
            }
            preview(out, text).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        if self.detail == Detail::Proposal {
            preview(out,"本次盘点将分别查询东库与西库的现有数量，两个库区都取得读数后再汇总。查询期间可以补充计量单位或排入后续任务。这只是一项计划，尚未取得读数。").await?;
        }
        propose_counts(out).await
    }
}

fn answer(requests: &[&str], m: &[Message]) -> Result<Value, CallError> {
    let updates = match requests {
        ["查库存", .., "生成标题"] => return Ok(json!("库存日报")),
        ["查库存", updates @ ..] => updates,
        _ => return Err(CallError::InvalidInput),
    };
    // 补充和通知可以分两次提交，续答要保留此前已确认的事实。
    let mut verified = false;
    let mut unit = false;
    for update in updates {
        match *update {
            "已复核" if !verified => verified = true,
            "注明单位" if !unit => unit = true,
            _ => return Err(CallError::InvalidInput),
        }
    }
    let prefix = if verified { "已复核，" } else { "" };
    Ok(json!(format!("{prefix}共{}件", total(m)?)))
}

async fn propose_counts(out: &Output) -> Result<(), CallError> {
    for (index, id, zone) in [(0, "east", "东库"), (1, "west", "西库")] {
        out.emit(Part::ToolStart {
            index,
            id: id.into(),
            name: "stock".into(),
        })
        .await?;
        out.emit(Part::Arguments {
            index,
            fragment: json!({"zone":zone}).to_string(),
        })
        .await?;
    }
    out.emit(Part::End(Stop::ToolUse)).await
}

// 本次运行已显示 Ready（序号 0）。跳号后只更新视图，不重建漏掉的事实。
#[derive(Default)]
pub struct Screen {
    shown: u64,
    pub missing: u64,
}

impl Screen {
    pub async fn advance(&mut self, monitor: &mut RunMonitor) -> Option<Progress> {
        while let Some(mut event) = monitor.next().await {
            if event.sequence <= self.shown {
                continue;
            }
            let gap = event.sequence - self.shown - 1;
            if gap > 0 {
                self.missing += gap;
                event = monitor.snapshot();
            }
            self.shown = event.sequence;
            return Some(event);
        }
        None
    }
}
