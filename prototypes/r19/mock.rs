//! 只供隔离工程。两次写入模拟成功路径，不能验证原子发布。
use super::{Action, Binding, Error, Session, SessionDirectory, SessionSnapshot};

/// 只有新建成功才持有，核对历史不能取得。
pub struct FirstAdmission(Session);

impl FirstAdmission {
    pub fn session(&self) -> &Session {
        &self.0
    }
}

fn first(op: &str, prompt: &str) -> Result<(String, Action), Error> {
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

impl SessionDirectory {
    pub fn create_first(
        &self,
        binding: &Binding,
        op: &str,
        prompt: &str,
    ) -> Result<FirstAdmission, Error> {
        let (key, action) = first(op, prompt)?;
        let mut session = self.create(binding.clone())?;
        session.apply(&key, action)?;
        Ok(FirstAdmission(session))
    }
}

impl SessionSnapshot {
    pub fn first_sequence(&self, binding: &Binding, op: &str, prompt: &str) -> Result<u64, Error> {
        if self.binding() != binding {
            return Err(Error::Binding);
        }
        let (key, action) = first(op, prompt)?;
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
