//! D47 接口样机。复用会话文件，仅模拟受信宿主的短文本运行。
use loushang::{
    agent::{self, Control, Exit, Failure, Limits, Report, Sample},
    ai::{self, Cancellation, Context, Reply, ToolCall},
    harness::{
        Action, Binding, Error, Session, SessionDirectory,
        governance::{Interaction, Product, Turn},
        inputs::{Change, Checkpoint, Lane, Receipt, Record, Request, View},
    },
};
use std::time::Duration;

pub struct Queued {
    session: Session,
    mark: Checkpoint,
    permit: Box<dyn Fn(&Request) -> bool + Send>,
}

/// 运行期间只能逐笔受理并取得受理后的队尾。
pub struct Inbox<'a>(&'a mut Queued);
impl Inbox<'_> {
    pub fn change(&mut self, request: Request) -> Result<Receipt, Error> {
        self.0.change(request)
    }
    pub fn checkpoint(&self) -> &Checkpoint {
        self.0.checkpoint()
    }
}

/// 仅交给独占原操作且获准新建的宿主。先保管启用依据，另核首条回执。
pub fn create_first_with_inputs(
    directory: &SessionDirectory,
    binding: &Binding,
    op: &str,
    prompt: &str,
    permit: impl Fn(&Request) -> bool + Send + 'static,
    save: impl FnOnce(&Checkpoint) -> Result<(), Error>,
) -> Result<Queued, Error> {
    if op.trim().is_empty() || op.len() > 128 || prompt.trim().is_empty() || prompt.len() > 16384 {
        return Err(Error::Invalid);
    }
    // 样机单独发布空根。正式版须符合 R19 的首条发布条件。
    let mut session = directory.create(binding.clone())?;
    let mark = session.create_inputs()?.checkpoint();
    save(&mark)?;
    session.apply(
        &format!("user/{op}"),
        Action::Begin {
            prompt: prompt.into(),
        },
    )?;
    Ok(Queued {
        session,
        mark,
        permit: Box::new(permit),
    })
}

impl Queued {
    pub fn session(&self) -> &Session {
        &self.session
    }
    pub fn checkpoint(&self) -> &Checkpoint {
        &self.mark
    }
    fn current(&mut self) -> Result<View, Error> {
        let view = self.session.inputs()?;
        if view.checkpoint() != self.mark {
            return Err(Error::Stale);
        }
        Ok(view)
    }
    /// 独占写者已核主体、目标和原单。返回后按原号保存完整进度。
    pub fn change(&mut self, request: Request) -> Result<Receipt, Error> {
        if !(self.permit)(&request) {
            return Err(Error::Denied);
        }
        let view = self.current()?;
        let receipt = self.session.change_inputs(&view, request.clone())?;
        let after = self.session.inputs()?;
        after.verify_prefix(&self.mark)?;
        if !after.find(&request.id).is_some_and(|r| {
            r.position == receipt.position
                && r.request == request
                && r.turn == view.turn()
                && r.leaf == view.leaf()
        }) {
            return Err(Error::Stale);
        }
        self.mark = after.checkpoint();
        Ok(receipt)
    }
    /// 按值交出唯一写者。样机只允许受信调用者提供离线、无工具、无历史的单次尝试。
    pub async fn drive(
        mut self,
        product: &mut dyn Product,
        ui: &mut dyn Interaction,
        timeout: Duration,
        turn: Turn,
        collect: impl FnMut(&mut Inbox<'_>) -> Result<(), Failure> + Send,
        authorize: impl FnMut(&Record) -> Result<(), Failure> + Send,
    ) -> Result<(Report, View), Failure> {
        ui.verify()?;
        if !(1..=3600).contains(&timeout.as_secs())
            || timeout.subsec_nanos() != 0
            || turn.options.adapter.is_none()
            || !product.tools().is_empty()
            || turn.include_history
            || turn.options.max_attempts != 1
            || turn.options.pairing != ai::Pairing::Strict
            || turn.model.id().to_string() != self.session.binding().model
        {
            return Err(Failure::Policy);
        }
        self.current().map_err(|_| Failure::Storage)?;
        let [first] = self.session.since(0).map_err(|_| Failure::Storage)? else {
            return Err(Failure::Policy);
        };
        let Action::Begin { prompt } = &first.action else {
            return Err(Failure::Policy);
        };
        let mut context = Context::user(prompt);
        context.system = Some(product.instructions());
        let limits = Limits {
            turns: turn.limits.turns,
            tools: 0,
        };
        let token = turn.options.cancellation.clone();
        let mut host = Host {
            queue: self,
            context,
            turn,
            ui,
            collect,
            authorize,
        };
        let report = agent::run(&mut host, limits, token).await;
        if report.exit == Exit::Failed(Failure::Storage) {
            return Err(Failure::Storage);
        }
        host.ui.verify()?;
        let finish = host
            .queue
            .session
            .apply(
                "finish",
                Action::Finish {
                    success: report.exit == Exit::Complete,
                    reason: if report.exit == Exit::Complete {
                        "complete"
                    } else {
                        "stopped"
                    }
                    .into(),
                },
            )
            .map_err(|_| Failure::Storage)?;
        host.publish(finish.sequence)?;
        let view = host.queue.current().map_err(|_| Failure::Storage)?;
        host.ui.verify()?;
        Ok((report, view))
    }
}

struct Host<'a, C, F> {
    queue: Queued,
    context: Context,
    turn: Turn,
    ui: &'a mut dyn Interaction,
    collect: C,
    authorize: F,
}

impl<C, F> Host<'_, C, F> {
    fn publish(&mut self, sequence: u64) -> Result<(), Failure> {
        let [entry] = self
            .queue
            .session
            .since(sequence - 1)
            .map_err(|_| Failure::Storage)?
        else {
            return Err(Failure::Storage);
        };
        self.ui.verify()?;
        self.ui.committed(entry);
        self.ui.verify()
    }
}

#[async_trait::async_trait]
impl<
    C: FnMut(&mut Inbox<'_>) -> Result<(), Failure> + Send,
    F: FnMut(&Record) -> Result<(), Failure> + Send,
> agent::Host for Host<'_, C, F>
{
    async fn accept_input(
        &mut self,
        kind: agent::InputKind,
        cancel: &Cancellation,
    ) -> Result<bool, Failure> {
        if kind == agent::InputKind::Mailbox {
            return Ok(false);
        }
        let lane = Lane::try_from(kind).map_err(|_| Failure::Policy)?;
        self.ui.verify()?;
        (self.collect)(&mut Inbox(&mut self.queue))?;
        self.ui.verify()?;
        let view = self.queue.current().map_err(|_| Failure::Storage)?;
        if lane == Lane::FollowUp && view.next(Lane::Steering).is_some() {
            return Err(Failure::Policy);
        }
        let Some(item) = view.next(lane) else {
            return Ok(false);
        };
        let Change::Submit { text, .. } = &item.request.change else {
            return Err(Failure::Policy);
        };
        (self.authorize)(item)?;
        self.ui.verify()?;
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        let sequence = self
            .queue
            .session
            .commit_input(&view, &item.request)
            .map_err(|_| Failure::Storage)?;
        let after = self.queue.current().map_err(|_| Failure::Storage)?;
        if after.committed().last() != Some((sequence, item)) || after.leaf() != sequence {
            return Err(Failure::Storage);
        }
        self.context.messages.push(ai::Message::User(text.clone()));
        self.publish(sequence)?;
        Ok(true)
    }
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        self.ui.verify()?;
        Ok(Sample {
            model: self.turn.model.clone(),
            context: self.context.clone(),
            options: self.turn.options.clone(),
        })
    }
    fn admit_sample(&mut self) -> Result<(), Failure> {
        self.queue.current().map_err(|_| Failure::Storage)?;
        self.ui.verify()
    }
    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        self.ui.verify()?;
        if reply.stop != ai::Stop::Complete || !reply.calls.is_empty() {
            return Err(Failure::Policy);
        }
        let op = format!("reply-{}", self.context.messages.len());
        let record = Action::Assistant {
            text: reply.text.clone(),
            calls: vec![],
        };
        let receipt = self
            .queue
            .session
            .apply(&op, record)
            .map_err(|_| Failure::Storage)?;
        if !receipt.fresh {
            return Err(Failure::Storage);
        }
        self.publish(receipt.sequence)?;
        self.context.messages.push(reply.clone().into());
        Ok(())
    }
    async fn execute(&mut self, _: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        Err(Failure::Policy)
    }
}
