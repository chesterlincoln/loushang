//! 受信的离线产品。只接受此次构造的非敏感资料及可选批注。
use loushang::{
    agent::Failure,
    ai::{Cancellation, Tool, ToolCall},
    harness::{
        Action, Binding, Session,
        governance::{Outcome, Product, Request, approval::Impact, call_key},
    },
};
use serde_json::json;
use std::{
    fs::Permissions,
    os::unix::fs::PermissionsExt,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
use tempfile::TempDir;

#[cfg(test)]
type Probe = Box<dyn Fn(&mut Impact) + Send>;

#[derive(Default)]
pub struct Archive {
    pub generation: Arc<AtomicU64>,
    target: String,
    #[cfg(test)]
    pub on_impact: Option<Probe>,
    pub saved: Vec<(String, ToolCall)>,
}

impl Archive {
    pub fn new(target: &str) -> Self {
        Self {
            target: target.into(),
            ..Self::default()
        }
    }

    #[cfg(test)]
    pub fn retarget(&mut self, target: &str) {
        self.target = target.to_owned();
        self.generation.fetch_add(1, Ordering::SeqCst);
    }
    fn version(&self) -> String {
        format!("archive/{}", self.generation.load(Ordering::SeqCst))
    }
}

#[async_trait::async_trait]
impl Product for Archive {
    fn instructions(&self) -> String {
        "归档当前条目".into()
    }
    fn tools(&self) -> Vec<Tool> {
        vec![Tool {
            name: "archive".into(),
            description: self.instructions(),
            parameters: json!({"type":"object","properties":{"note":{"type":"string"}},"additionalProperties":false}),
        }]
    }
    fn revision(&self) -> String {
        "local/v1".into()
    }
    fn inspect(&self, c: &ToolCall) -> Request {
        if c.arguments.get("note").is_some_and(|v| v == "禁止归档") {
            return Request::Observed(Outcome {
                failed: true,
                content: "产品拒绝".into(),
            });
        }
        Request::Approval {
            summary: self.instructions(),
            version: self.version(),
        }
    }
    fn impact(&self, c: &ToolCall, version: &str) -> Result<Option<Impact>, Failure> {
        let args = c.arguments.as_object().ok_or(Failure::Policy)?;
        if version != self.version()
            || c.name != "archive"
            || !args.iter().all(|(key, v)| key == "note" && v.is_string())
        {
            return Err(Failure::Policy);
        }
        let impact = Impact {
            action: "归档".into(),
            target: self.target.clone(),
            parameters: "保留原件，按原文追加批注".into(),
            permissions: "读取当前条目，写入本地归档箱".into(),
            consequences: "增加一份副本，不外发".into(),
        };
        #[cfg(test)]
        if let Some(f) = &self.on_impact {
            let mut probe = impact;
            f(&mut probe);
            return Ok(Some(probe));
        }
        Ok(Some(impact))
    }
    async fn perform(
        &mut self,
        c: &ToolCall,
        version: &str,
        cancel: &Cancellation,
    ) -> Result<Outcome, Failure> {
        if version != self.version() || cancel.is_cancelled() {
            return Ok(Outcome {
                failed: true,
                content: "未执行".into(),
            });
        }
        self.saved.push((self.target.clone(), c.clone()));
        Ok(Outcome {
            failed: false,
            content: "已记录".into(),
        })
    }
}

pub fn session(model: &str) -> Result<(TempDir, Session), Box<dyn std::error::Error>> {
    let root = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()?;
    let writer = Session::open(
        root.path(),
        Binding {
            session: "demo".into(),
            workspace: "private".into(),
            product: "archive".into(),
            model: model.into(),
        },
    )?;
    Ok((root, writer))
}

pub fn prepare(
    p: &Archive,
    note: &str,
) -> Result<(TempDir, Session, ToolCall), Box<dyn std::error::Error>> {
    let (root, mut writer) = session("offline")?;
    let call = request(&mut writer, p, "one", note)?;
    Ok((root, writer, call))
}

pub fn request(
    writer: &mut Session,
    p: &Archive,
    id: &str,
    note: &str,
) -> Result<ToolCall, Box<dyn std::error::Error>> {
    let call = ToolCall {
        id: id.into(),
        name: "archive".into(),
        arguments: json!({"note":note}),
    };
    writer.apply(
        &format!("ask-{id}"),
        Action::Begin {
            prompt: p.instructions(),
        },
    )?;
    writer.apply(
        &format!("reply-{id}"),
        Action::Assistant {
            text: String::new(),
            calls: vec![call_key(p, &call).ok_or("未选择工具")?],
        },
    )?;
    Ok(call)
}
