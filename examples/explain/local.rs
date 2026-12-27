#[path = "model.rs"]
mod model;
use super::Error;
use loushang::{
    agent::{Exit, Failure},
    ai::{CallOptions, Catalog, Model},
    harness::{
        Action, Binding, Entry, Session,
        governance::{Interaction, Product, Start, Turn},
        managed::{Access, Control, Managed},
        tools::Registration,
    },
    hosting::{Cancellation, WorkspaceRoots},
};
use serde_json::Value;
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

#[derive(PartialEq, Clone, Copy)]
pub enum Mode {
    Ok,
    NoStore,
    Revoke,
}
impl Mode {
    pub fn parse() -> Result<Self, Error> {
        let mut args = std::env::args_os().skip(1);
        match (args.next(), args.next()) {
            (None, None) => Ok(Self::Ok),
            (Some(arg), None) if arg == "--no-store" => Ok(Self::NoStore),
            (Some(arg), None) if arg == "--revoke" => Ok(Self::Revoke),
            _ => Err("参数无效".into()),
        }
    }
}
pub struct Run<'a> {
    pub roots: &'a WorkspaceRoots,
    pub state: &'a Path,
    pub mode: Mode,
    pub stop: &'a Cancellation,
}
fn tools(mixed: bool) -> &'static [&'static str] {
    if mixed {
        &["ls", "find", "grep", "read_lines", "read"]
    } else {
        &["ls", "find", "grep"]
    }
}
struct Host<'a> {
    run: &'a Run<'a>,
    binding: Binding,
    mixed: bool,
    revoked: bool,
}
impl Control for Host<'_> {
    fn permits(&self, b: &Binding, a: Access<'_>) -> bool {
        if *b != self.binding {
            return false;
        }
        let expected = tools(self.mixed);
        match a {
            Access::Bind(_, names) => names == expected,
            Access::Publish(rows) => {
                rows.iter()
                    .map(|r| r.name.as_str())
                    .eq(expected.iter().copied())
                    && rows.iter().all(|r| r.allowed && r.source == "coding")
            }
            Access::Read | Access::Run { recorded: false } => true,
            _ => false,
        }
    }
}
#[async_trait::async_trait]
impl Interaction for Host<'_> {
    fn verify(&self) -> Result<(), Failure> {
        if self.revoked {
            return Err(Failure::Policy);
        }
        self.run.roots.verify().map_err(|_| Failure::Policy)
    }
    fn text(&mut self, _: &str) {}
    fn committed(&mut self, entry: &Entry) {
        if self.mixed
            && self.run.mode == Mode::Revoke
            && matches!(&entry.action,Action::Observe{content,..} if content.contains("E_ZERO"))
        {
            self.revoked = true;
            self.run.stop.cancel();
        }
    }
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        None
    }
}

// 每次模型回复只准发起一个调用，观察必须接在同一调用键之后。
// 动态工具表或并发调用需要宿主另行关联完整调用，不能套用这个固定剧本。
fn observation<'a>(before: &Entry, after: &'a Entry) -> Result<&'a str, Error> {
    let Action::Assistant { calls, .. } = &before.action else {
        return Err("缺少原始调用".into());
    };
    let Action::Observe {
        call,
        content,
        failed: false,
    } = &after.action
    else {
        return Err("未成功读取".into());
    };
    if calls.as_slice() != std::slice::from_ref(call) || content.contains("PRIVATE") {
        return Err("调用不符或披露越界".into());
    }
    Ok(content)
}
fn transcript(entries: &[Entry]) -> Result<(Vec<&str>, &str), Error> {
    let mut observations = Vec::new();
    let mut answer = "";
    for pair in entries.windows(2) {
        match &pair[1].action {
            Action::Observe { .. } => observations.push(observation(&pair[0], &pair[1])?),
            Action::Assistant { text, .. } => answer = text,
            _ => {}
        }
    }
    Ok((observations, answer))
}
fn visible_page(observations: &[&str]) -> Result<Value, Error> {
    let first = observations.first().ok_or("缺少已提交观察")?;
    let page: Value = serde_json::from_str(first)?;
    if page["truncated"] != false || page["incomplete"] != false {
        return Err("请核对未取完的页或遗漏".into());
    }
    Ok(page)
}
fn audit(entries: &[Entry], mixed: bool, revoked: bool) -> Result<String, Error> {
    let (observations, answer) = transcript(entries)?;
    let page = visible_page(&observations)?;
    let id = page["id"].as_str().ok_or("缺少报告号")?;
    if mixed {
        check_read(&observations[1..], answer, revoked)?;
    } else {
        check_search(&page, observations.len(), answer, id)?;
    }
    Ok(id.into())
}
fn check_search(page: &Value, count: usize, answer: &str, id: &str) -> Result<(), Error> {
    if count != 1 || page["rows"] != serde_json::json!([{"path":"src/bill.rs","line":2,"byte":8}]) {
        return Err("命中位置未核准".into());
    }
    if answer != format!("{id} src/bill.rs 第 99 行") {
        return Err("错行对照未触发".into());
    }
    Ok(())
}
fn check_read(rows: &[&str], answer: &str, revoked: bool) -> Result<(), Error> {
    let line: Value = serde_json::from_str(rows.first().ok_or("缺少行段")?)?;
    if line["text"] != "E_ZERO\n" {
        return Err("行段不符".into());
    }
    match (revoked, rows, answer) {
        (true, [_], "") | (false, [_, "zero rejected"], "第 98 行") => Ok(()),
        _ => Err("撤权或错行对照未通过".into()),
    }
}
async fn ask(session: &mut Managed<'_>, mixed: bool, turn: Turn) -> Result<(), Error> {
    let rows = tools(mixed)
        .iter()
        .map(|n| Registration {
            name: n.to_string(),
            source: "coding".into(),
            allowed: true,
        })
        .collect::<Vec<_>>();
    let current = session.status()?.selection;
    let view = session.publish(&current, &rows)?;
    let result = session
        .start(&view, "check", "定位 E_ZERO", turn, None)
        .await?;
    if !matches!(result,Start::Finished(r) if r.exit==Exit::Complete && r.tools==if mixed {3}else{1})
    {
        return Err("未完成".into());
    }
    Ok(())
}

impl Run<'_> {
    pub async fn start(&self, p: &mut dyn Product, mixed: bool) -> Result<String, Error> {
        if mixed && self.mode == Mode::NoStore {
            return Err("未批准保存行段".into());
        }
        self.roots.verify()?;
        let model = Catalog::builtin()?
            .resolve("deepseek:deepseek-v4-pro")?
            .clone();
        let binding = Binding {
            session: if mixed { "read" } else { "locate" }.into(),
            workspace: p.revision(),
            product: "coding.inquiry.v1".into(),
            model: model.id().to_string(),
        };
        self.execute(p, mixed, model, binding).await
    }
    async fn execute(
        &self,
        p: &mut dyn Product,
        mixed: bool,
        model: Model,
        binding: Binding,
    ) -> Result<String, Error> {
        let mut host = Host {
            run: self,
            binding: binding.clone(),
            mixed,
            revoked: false,
        };
        let sends = Arc::new(AtomicUsize::new(0));
        let mut turn = Turn::new(model.clone());
        turn.options = CallOptions::with_adapter(model::Stub {
            mixed,
            sends: sends.clone(),
        });
        turn.options.cancellation = self.stop.clone();
        let writer = Session::open(self.state, binding.clone())?;
        let (mut session, mut recovery) = Managed::bind(writer, p, &mut host, model, tools(mixed))?;
        let result = ask(&mut session, mixed, turn).await;
        drop(session);
        if recovery.take()?.is_some() {
            return Err("出现未决操作".into());
        }
        self.finish(binding, mixed, host.revoked, &sends, result)
    }
    fn finish(
        &self,
        binding: Binding,
        mixed: bool,
        revoked: bool,
        sends: &AtomicUsize,
        result: Result<(), Error>,
    ) -> Result<String, Error> {
        // 合成目录的只读审计者单独获准重开日志。撤权后不得再向原主体披露。
        let log = Session::open(self.state, binding)?;
        let id = audit(log.since(0)?, mixed, revoked)?;
        if revoked {
            if sends.load(Ordering::SeqCst) != 2 || result.is_ok() {
                return Err("未完成撤权核对".into());
            }
            return Err("主体已撤权".into());
        }
        result?;
        self.roots.verify()?;
        Ok(id)
    }
}
