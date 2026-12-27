//! 受信宿主的一次历史转交。原型只接内存收件器。
#![forbid(unsafe_code)]
mod permit;
use loushang::{ai::*, apphost::selection::Choice};
use std::{
    ops::Range,
    sync::{Arc, Mutex},
};

/// 受信原件提供方确认本条已提交、来源完整，允许预览这个范围。
pub struct Source<'a> {
    pub entry: u64,
    pub revision: u64,
    pub reply: &'a Reply,
    pub bytes: Range<usize>,
}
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

/// 受信接收方在本次调用内固定配置。记录器也须独立获准读取本次材料。
pub trait Receiver: Adapter + Recorder {
    fn target(&self) -> (&Model, &str, &str);
}

#[derive(Debug, PartialEq, Eq)]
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
pub struct Preview {
    scope: Arc<Scope>,
    options: CallOptions,
}
impl Preview {
    pub fn review(&self) -> &Review {
        &self.scope.review
    }
}
pub struct Ticket(Preview);

#[derive(Default)]
pub struct Desk {
    current: Option<Arc<Scope>>,
    check_required: bool,
}
impl Drop for Desk {
    fn drop(&mut self) {
        self.revoke();
    }
}

impl Desk {
    pub fn revoke(&mut self) {
        if let Some(current) = self.current.take() {
            current.revoker.revoke();
        }
    }

    pub fn revoker(&self) -> Result<Revoker, Error> {
        self.current
            .as_ref()
            .map(|s| s.revoker.clone())
            .ok_or(Error::Stale)
    }

    fn check(&self, p: &Preview) -> Result<(), Error> {
        if !Arc::ptr_eq(self.current.as_ref().ok_or(Error::Stale)?, &p.scope)
            || !p.scope.revoker.active()
        {
            return Err(Error::Stale);
        }
        Ok(())
    }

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
        self.current = Some(scope.clone());
        Ok(Preview { scope, options })
    }

    pub fn approve(&self, p: Preview) -> Result<Ticket, Error> {
        self.check(&p)?;
        Ok(Ticket(p))
    }

    pub async fn run(
        &mut self,
        Ticket(p): Ticket,
        current: &Choice,
        source: Source<'_>,
    ) -> Result<Reply, Error> {
        // 先应用权威快照中的变化，过期票不能掩盖当前队列应失效的事实。
        if let Some(scope) = &self.current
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
        self.revoke();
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
