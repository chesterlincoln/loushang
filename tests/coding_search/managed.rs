//! 复用下游的受信宿主与协议编码。用真实磁盘日志核对拒绝位置。
#[path = "../../examples/find_error/local.rs"]
mod local;
use super::Repo;
use local::{Host, ModelStub};
use loushang::{
    agent::{Exit, Failure},
    ai::{
        Adapter, CallError, CallOptions, Catalog, Model, Output, Request as Sample, Tool, ToolCall,
    },
    harness::{
        Action, Binding, Session,
        governance::{Outcome, Product, Request, Start, Turn},
        managed::{Error, Managed},
        tools::{Change, Registration},
    },
    hosting::{Cancellation, WorkspaceRoots},
};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

const TOOLS: [&str; 3] = ["ls", "find", "grep"];

struct Attempt {
    sends: Arc<AtomicUsize>,
    allowed: bool,
}
#[async_trait::async_trait]
impl Adapter for Attempt {
    fn prepare(&self, r: Sample<'_>) -> Result<Value, CallError> {
        let names: Vec<_> = r.context.tools.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(
            names,
            if self.allowed {
                &TOOLS[..]
            } else {
                &TOOLS[..2]
            }
        );
        Ok(json!(["probe","grep",{"term":"E_ZERO","cursor":""}]))
    }
    async fn send(&self, p: &Value, out: &Output) -> Result<(), CallError> {
        self.sends.fetch_add(1, Ordering::SeqCst);
        ModelStub(false).send(p, out).await
    }
}

// 在扫描成功与治理层记录之间撤销根，观察能否越过交付前检查。
struct Revoke<'a> {
    roots: &'a WorkspaceRoots,
    inner: &'a mut dyn Product,
    reached: std::cell::Cell<bool>,
}
#[async_trait::async_trait]
impl Product for Revoke<'_> {
    fn revision(&self) -> String {
        self.inner.revision()
    }
    fn instructions(&self) -> String {
        self.inner.instructions()
    }
    fn tools(&self) -> Vec<Tool> {
        self.inner.tools()
    }
    fn inspect(&self, call: &ToolCall) -> Request {
        let result = self.inner.inspect(call);
        assert!(
            matches!(&result,Request::Observed(o) if !o.failed && o.content.contains("src/a.rs"))
        );
        self.reached.set(true);
        self.roots.revoke();
        result
    }
    async fn perform(
        &mut self,
        _: &ToolCall,
        _: &str,
        _: &Cancellation,
    ) -> Result<Outcome, Failure> {
        panic!("unexpected write")
    }
}
fn writer(repo: &Repo, binding: &Binding) -> Session {
    Session::open(repo.tmp.path().join("state"), binding.clone()).unwrap()
}
fn turn(model: &Model, repo: &Repo, allowed: bool, sends: &Arc<AtomicUsize>) -> Turn {
    let mut turn = Turn::new(model.clone());
    turn.options = CallOptions::with_adapter(Attempt {
        allowed,
        sends: sends.clone(),
    });
    turn.options.cancellation = repo.stop.clone();
    turn
}
async fn probe(repo: &Repo, product: &mut dyn Product, allowed: bool) {
    let model = Catalog::builtin()
        .unwrap()
        .resolve("deepseek:deepseek-v4-pro")
        .unwrap()
        .clone();
    let binding = Binding {
        product: "coding.search.v1".into(),
        session: "refusals".into(),
        workspace: product.revision(),
        model: model.id().to_string(),
    };
    let mut host = Host {
        roots: &repo.roots,
        binding: binding.clone(),
        answer: String::new(),
        report: None,
        allow: true,
    };
    let sends = Arc::new(AtomicUsize::new(0));
    let (mut session, mut recovery) = Managed::bind(
        writer(repo, &binding),
        product,
        &mut host,
        model.clone(),
        &TOOLS,
    )
    .unwrap();
    let before = session.status().unwrap().selection;
    let mut rows = TOOLS.map(|name| Registration {
        name: name.into(),
        source: "coding".into(),
        allowed: true,
    });
    let mut view = session.publish(&before, &rows).unwrap();
    if !allowed {
        rows[2].allowed = false;
        let reduced = session.publish(&view, &rows).unwrap();
        view = session.edit(&reduced, Change::ResetAll).unwrap();
    }
    let result = session
        .start(
            &view,
            "probe",
            "查找",
            turn(&model, repo, allowed, &sends),
            None,
        )
        .await;
    if allowed {
        assert!(matches!(result, Err(Error::Run(Failure::Policy))));
        assert!(matches!(session.status(), Err(Error::Run(Failure::Policy))));
    } else {
        assert!(
            matches!(result,Ok(Start::Finished(r)) if r.exit==Exit::Failed(Failure::Model(CallError::Protocol)) && r.tools==0)
        );
    }
    drop(session);
    assert!(recovery.take().unwrap().is_none());
    assert_eq!(sends.load(Ordering::SeqCst), 1);
    assert!(host.answer.is_empty() && host.report.is_none());
    let log = writer(repo, &binding);
    assert!(
        !log.since(0)
            .unwrap()
            .iter()
            .any(|entry| matches!(entry.action, Action::Observe { .. }))
    );
}
#[tokio::test(flavor = "current_thread")]
async fn explicit_grep_rejected_after_downgrade() {
    let repo = Repo::new();
    repo.write("src/a.rs", "E_ZERO");
    probe(&repo, &mut repo.open(), false).await;
}
#[tokio::test(flavor = "current_thread")]
async fn revoked_after_inspect_before_commit() {
    let repo = Repo::new();
    repo.write("src/a.rs", "E_ZERO");
    let mut search = repo.open();
    let mut product = Revoke {
        inner: &mut search,
        roots: &repo.roots,
        reached: false.into(),
    };
    probe(&repo, &mut product, true).await;
    assert!(product.reached.get());
}
