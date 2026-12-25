use super::*;
use std::collections::HashMap;
pub(super) struct Inner {
    pub phase: Phase,
    pub lines: Vec<Line>,
    pub writer: Uuid,
    pub draft: String,
    pub status: String,
    pub preview: Option<String>,
    prompts: HashMap<String, String>,
    answers: HashMap<u64, bool>,
}
impl Inner {
    fn record(&mut self, kind: &str, text: &str) {
        self.lines.push(Line {
            sequence: self.lines.len() as u64 + 1,
            kind: kind.into(),
            text: text.into(),
        });
    }
    pub fn stop(&mut self) {
        if matches!(self.phase, Phase::Pending(_) | Phase::Running) {
            self.preview = None;
            self.record("stop", "已取消");
            self.phase = Phase::Idle;
            self.status = "已取消".into();
        }
    }
}
impl App {
    pub fn demo() -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                phase: Phase::Idle,
                lines: vec![],
                writer: Uuid::new_v4(),
                draft: String::new(),
                status: "就绪".into(),
                preview: None,
                prompts: HashMap::new(),
                answers: HashMap::new(),
            })),
        }
    }
    pub async fn shutdown(&self) -> Result<(), Error> {
        let mut s = lock(&self.inner)?;
        s.stop();
        s.phase = Phase::Closed;
        Ok(())
    }
}
impl Client {
    /// Returns true only for a new request.
    pub fn send(&self, op: &str, prompt: &str) -> Result<bool, Error> {
        let mut s = self.owner()?;
        if prompt.trim().is_empty() || prompt.len() > 16384 || op.is_empty() || op.len() > 128 {
            return Err(Error::Invalid);
        }
        if let Some(old) = s.prompts.get(op) {
            return if old == prompt {
                Ok(false)
            } else {
                Err(Error::Conflict)
            };
        }
        if s.phase != Phase::Idle {
            return Err(Error::Busy);
        }
        s.prompts.insert(op.into(), prompt.into());
        s.record("user", prompt);
        s.record("proposal", "模拟写入 source");
        s.preview = Some("模拟写入 source".into());
        s.phase = Phase::Pending(s.lines.len() as u64);
        s.status = "请审批".into();
        Ok(true)
    }
    pub fn approve(&self, proposal: u64, allow: bool) -> Result<bool, Error> {
        let mut s = self.owner()?;
        if let Some(old) = s.answers.get(&proposal) {
            return if *old == allow {
                Ok(false)
            } else {
                Err(Error::Conflict)
            };
        }
        if s.phase != Phase::Pending(proposal) {
            return Err(Error::Stale);
        }
        s.answers.insert(proposal, allow);
        let text = if allow { "已批准" } else { "已拒绝" };
        s.record("decision", text);
        s.status = text.into();
        s.phase = Phase::Idle;
        s.preview = None;
        Ok(true)
    }
}
