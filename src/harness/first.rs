//! 新建、运行和回查共用同一个用户操作身份。
use super::{Action, Binding, Error, Session, SessionSnapshot};

/// 只有新建成功才持有，核对历史不能取得。
/// 持有独占写权，不证明外发或执行授权。丢弃会释放写锁，保留原历史。
pub struct FirstAdmission(pub(super) Session);

impl FirstAdmission {
    /// 只读核对首条记录。禁止从历史或回执重新生成执行权。
    pub fn session(&self) -> &Session {
        &self.0
    }
}

pub(super) fn begin(op: &str, prompt: &str) -> Result<(String, Action), Error> {
    if op.len() > 128 || prompt.len() > 16384 || op.trim().is_empty() || prompt.trim().is_empty() {
        return Err(Error::Invalid);
    }
    Ok((
        format!("user/{op}"),
        Action::Begin {
            prompt: prompt.into(),
        },
    ))
}

impl SessionSnapshot {
    /// 核对本地根的第一条记录。可见不代表同步已确认，另核原意图和独立回执。
    /// 空根报 Stale，分支或不同的首条报 Conflict。此操作不会接管会话。
    pub fn first_sequence(&self, binding: &Binding, op: &str, prompt: &str) -> Result<u64, Error> {
        if self.binding() != binding {
            return Err(Error::Binding);
        }
        let (key, action) = begin(op, prompt)?;
        if !self.ancestry().is_empty() {
            return Err(Error::Conflict);
        }
        let entry = self.since(0)?.first().ok_or(Error::Stale)?;
        if entry.op != key || entry.action != action {
            return Err(Error::Conflict);
        }
        Ok(entry.sequence)
    }
}
