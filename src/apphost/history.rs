//! 受信单写者的一次历史转交。每个会话、分支与控制代分别持有 Desk。
//! 在来源、接收方或权限变化之前撤销本代。这里只作本地准入，不代替会话提交。
#[path = "../ai/attempt_guard.rs"]
mod permit;
use super::selection::Choice;
use crate::ai::{
    self, Adapter, CallError, CallOptions, Context, Generation, Message, Model, Recorder, Reply,
    Stop, complete,
};
use std::{
    ops::Range,
    sync::{Arc, Mutex, Weak},
};

/// 受信原件提供方确认本条已提交、来源完整，允许预览这个范围。
pub struct Source<'a> {
    pub entry: u64,
    pub revision: u64,
    pub reply: &'a Reply,
    pub bytes: Range<usize>,
}
/// 只限制同一逻辑调用内的尝试。Once 允许首片前明确不可用时再试一次。
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Retry {
    Never,
    Once,
}

/// 同一只读视图既供有权者确认，也供出队时重建请求。
pub struct Review {
    pub choice: Choice,
    pub entry: u64,
    pub revision: u64,
    pub bytes: Range<usize>,
    pub excerpt: String,
    pub question: String,
    pub retry: Retry,
}

/// 受信适配器和记录器。二者均须获准读取本次材料及必要的终态元数据。
/// 只装配一个固定出口。目标与凭证必须经独立核准，禁止隐式重试和改投。
/// 真实 HTTP 实现须在提交前再核实本代账号和实际 URL。
pub trait Receiver: Adapter + Recorder {
    fn target(&self) -> (&Model, &str, &str);
}

#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    Stale,
    Source,
    Target,
    CheckRequired,
    Call(CallError),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Stale => f.write_str("许可失效，请重新核对原文和收件方"),
            Self::Source => f.write_str("请核对已完成回复与所选原文范围"),
            Self::Target => f.write_str("收件方不符，请重新核对账号和目标"),
            Self::CheckRequired => f.write_str("先核对原调用，不能再次提交"),
            Self::Call(e) => write!(f, "调用失败（{e}）"),
        }
    }
}
impl std::error::Error for Error {}
impl From<CallError> for Error {
    fn from(error: CallError) -> Self {
        Self::Call(error)
    }
}

/// 只关闭本代的新正文借用。已放行步骤仍须查原记录和收件结果。
#[derive(Clone)]
pub struct Revoker(Arc<Mutex<Option<permit::Controller>>>);
impl Revoker {
    pub fn revoke(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).take();
    }
    fn active(&self) -> bool {
        self.0.lock().is_ok_and(|v| v.is_some())
    }
}

struct Scope {
    review: Review,
    revoker: Revoker,
}
impl Drop for Scope {
    fn drop(&mut self) {
        self.revoker.revoke();
    }
}

/// 单次本地确认。拒绝时丢弃预览，受信宿主另行清理已展示的副本。
pub struct Preview {
    scope: Arc<Scope>,
    options: CallOptions,
}
impl Preview {
    pub fn review(&self) -> &Review {
        &self.scope.review
    }
}
/// 原宿主一次出队的许可。不可复制，不能作为恢复或再次发送的凭据。
pub struct Ticket(Preview);

/// 单个可信控制代。只有预览、票据或正在运行的 future 持有内容与回调。
#[derive(Default)]
pub struct Desk {
    current: Weak<Scope>,
    check_required: bool,
}
impl Drop for Desk {
    fn drop(&mut self) {
        self.revoke();
    }
}

impl Desk {
    pub fn revoke(&mut self) {
        if let Some(current) = std::mem::take(&mut self.current).upgrade() {
            current.revoker.revoke();
        }
    }

    /// 开始调用前由控制方保留，以便在退避或在途时撤权。
    pub fn revoker(&self) -> Result<Revoker, Error> {
        self.current
            .upgrade()
            .map(|s| s.revoker.clone())
            .ok_or(Error::Stale)
    }

    fn check(&self, p: &Preview) -> Result<(), Error> {
        if !Weak::ptr_eq(&self.current, &Arc::downgrade(&p.scope)) || !p.scope.revoker.active() {
            return Err(Error::Stale);
        }
        Ok(())
    }

    /// 先关闭旧代，校验已获准的原件和目标后再冻结预览。失败不恢复旧票。
    pub fn preview<T: Receiver + 'static>(
        &mut self,
        choice: &Choice,
        s: Source<'_>,
        question: &str,
        retry: Retry,
        receiver: Arc<T>,
    ) -> Result<Preview, Error> {
        self.revoke();
        if self.check_required {
            return Err(Error::CheckRequired);
        }
        if receiver.target() != (&choice.model, &choice.account, &choice.url) {
            return Err(Error::Target);
        }
        let review = Review::select(choice, s, question, retry)?;
        let options = CallOptions {
            adapter: Some(receiver.clone()),
            recorder: Some(receiver),
            generation: Generation {
                reasoning: choice.requested.clone(),
                ..Generation::default()
            },
            max_attempts: match retry {
                Retry::Never => 1,
                Retry::Once => 2,
            },
            ..CallOptions::default()
        };
        let (options, controller) = permit::protect(options)?;
        let revoker = Revoker(Arc::new(Mutex::new(Some(controller))));
        let scope = Arc::new(Scope { review, revoker });
        self.current = Arc::downgrade(&scope);
        Ok(Preview { scope, options })
    }

    pub fn approve(&self, p: Preview) -> Result<Ticket, Error> {
        self.check(&p)?;
        Ok(Ticket(p))
    }

    /// 用独立查询的当前选择和原件复核出队，丢弃在途调用或调用失败后禁止盲目重发。
    /// 返回值须核对 stop，只有 Complete 才能按完成处理。
    pub async fn run(
        &mut self,
        Ticket(p): Ticket,
        current: &Choice,
        source: Source<'_>,
    ) -> Result<Reply, Error> {
        // 先应用权威快照中的变化，过期票不能掩盖当前队列应失效的事实。
        if let Some(scope) = self.current.upgrade()
            && !scope.review.matches(current, source)
        {
            self.revoke();
        }
        self.check(&p)?;
        self.check_required = true;
        let review = &p.scope.review;
        let ctx = Context {
            messages: vec![
                Message::AssistantText(review.excerpt.clone()),
                Message::User(review.question.clone()),
            ],
            ..Context::default()
        };
        let result = complete(&review.choice.model, ctx, p.options).await;
        self.check_required = result.is_err();
        Ok(result?)
    }
}

impl Review {
    fn matches(&self, current: &Choice, s: Source<'_>) -> bool {
        self.entry == s.entry
            && self.revision == s.revision
            && self.bytes == s.bytes
            && s.read() == Ok(self.excerpt.as_str())
            && same_choice(&self.choice, current)
    }

    fn select(c: &Choice, s: Source<'_>, question: &str, retry: Retry) -> Result<Self, Error> {
        let excerpt = s.read()?;
        if question.len() > 65536 || excerpt.len() > 65536 {
            return Err(CallError::Limit.into());
        }
        if question.trim().is_empty() || excerpt.trim().is_empty() {
            return Err(CallError::InvalidInput.into());
        }
        Ok(Self {
            choice: Choice {
                version: c.version,
                model: c.model.clone(),
                origin: c.origin,
                account: c.account.clone(),
                url: c.url.clone(),
                requested: c.requested.clone(),
                effective: c.effective.clone(),
            },
            entry: s.entry,
            revision: s.revision,
            bytes: s.bytes,
            excerpt: excerpt.into(),
            question: question.into(),
            retry,
        })
    }
}

impl<'a> Source<'a> {
    fn read(&self) -> Result<&'a str, Error> {
        if self.reply.stop != Stop::Complete || !self.reply.calls.is_empty() {
            return Err(Error::Source);
        }
        self.reply.text.get(self.bytes.clone()).ok_or(Error::Source)
    }
}

fn same_choice(a: &Choice, b: &Choice) -> bool {
    (
        a.version,
        &a.model,
        a.origin,
        &a.account,
        &a.url,
        &a.requested,
        &a.effective,
    ) == (
        b.version,
        &b.model,
        b.origin,
        &b.account,
        &b.url,
        &b.requested,
        &b.effective,
    )
}
