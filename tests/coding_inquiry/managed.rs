//! 两个静态装配各占一个会话。测试主体在合成目录获准尝试过量发布。
use super::{Repo, accepted, authorize, grant, registry};
use loushang::{
    agent::{Exit, Failure},
    ai::{Adapter, CallError, CallOptions, Catalog, Message, Model, Output, Part, Request, Stop},
    harness::{
        Action, Binding, Entry, Session,
        governance::{Interaction, Product, Start, Turn},
        managed::{Access, Control, Error, Managed},
        tools::{Error as Choice, Registration, View},
    },
    hosting::Cancellation,
};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

struct Probe(Arc<AtomicUsize>);
#[async_trait::async_trait]
impl Adapter for Probe {
    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        let ctx = request.context;
        assert_eq!(ctx.tools.len(), 128);
        assert_eq!(ctx.tools[127].name, "tool122");
        match ctx.messages.last() {
            Some(Message::User(_)) => Ok(json!(true)),
            Some(Message::Tool {
                id,
                content,
                failed: false,
            }) if id == "last" && content == "E_ZERO reference" => Ok(json!(false)),
            _ => Err(CallError::Protocol),
        }
    }
    async fn send(&self, ask: &Value, out: &Output) -> Result<(), CallError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        if *ask == true {
            out.emit(Part::ToolStart {
                index: 0,
                id: "last".into(),
                name: "tool122".into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index: 0,
                fragment: json!({"path":"info.rs"}).to_string(),
            })
            .await?;
            out.emit(Part::End(Stop::ToolUse)).await
        } else {
            out.emit(Part::Text("ok".into())).await?;
            out.emit(Part::End(Stop::Complete)).await
        }
    }
}

struct Host<'a> {
    binding: &'a Binding,
    stop: Option<&'a Cancellation>,
}
impl Control for Host<'_> {
    fn permits(&self, b: &Binding, access: Access<'_>) -> bool {
        b == self.binding
            && matches!(
                access,
                Access::Bind(..)
                    | Access::Read
                    | Access::Publish(_)
                    | Access::Run { recorded: false }
            )
    }
}
#[async_trait::async_trait]
impl Interaction for Host<'_> {
    fn text(&mut self, _: &str) {}
    fn committed(&mut self, entry: &Entry) {
        if matches!(entry.action, Action::Observe { .. })
            && let Some(stop) = self.stop
        {
            stop.cancel();
        }
    }
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        panic!("unexpected approval")
    }
}
fn turn(model: &Model, repo: &Repo, sends: &Arc<AtomicUsize>) -> Turn {
    let mut t = Turn::new(model.clone());
    t.options = CallOptions::with_adapter(Probe(sends.clone()));
    t.options.cancellation = repo.stop.clone();
    t
}
fn writer(repo: &Repo, b: &Binding) -> Session {
    Session::open(repo.root.path().join("private"), b.clone()).unwrap()
}
fn publish(session: &mut Managed<'_>, names: &[&str]) -> View {
    let initial = session.status().unwrap().selection;
    let mut rows: Vec<_> = names
        .iter()
        .map(|name| Registration {
            name: name.to_string(),
            source: "coding".into(),
            allowed: true,
        })
        .collect();
    let view = session.publish(&initial, &rows).unwrap();
    assert_eq!(view.active(), names);
    rows.push(Registration {
        name: "extra".into(),
        source: "coding".into(),
        allowed: true,
    });
    assert!(matches!(
        session.publish(&view, &rows),
        Err(Error::Choice(Choice::Limit))
    ));
    assert!(!session.status().unwrap().published);
    session.publish(&view, &rows[..128]).unwrap()
}
async fn exercise(repo: &Repo, p: &mut dyn Product, prior: Option<&View>) -> View {
    let model = Catalog::builtin()
        .unwrap()
        .resolve("deepseek:deepseek-v4-pro")
        .unwrap()
        .clone();
    let binding = Binding {
        session: if prior.is_some() { "new" } else { "original" }.into(),
        product: "coding.inquiry.v1".into(),
        workspace: p.revision(),
        model: model.id().to_string(),
    };
    let mut host = Host {
        binding: &binding,
        stop: prior.map(|_| &repo.stop),
    };
    let names = p.tools();
    let names: Vec<_> = names.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names.len(), 128);
    let (mut session, mut recovery) =
        Managed::bind(writer(repo, &binding), p, &mut host, model.clone(), &names).unwrap();
    let view = publish(&mut session, &names);
    let sends = Arc::new(AtomicUsize::new(0));
    if let Some(old) = prior {
        assert_eq!(old.revision(), view.revision());
        let denied = session
            .start(old, "wrong", "old", turn(&model, repo, &sends), None)
            .await;
        assert!(matches!(denied, Err(Error::Choice(Choice::Stale))));
        assert_eq!(sends.load(Ordering::SeqCst), 0);
    }
    let result = session
        .start(&view, "current", "read", turn(&model, repo, &sends), None)
        .await;
    drop(session);
    assert!(recovery.take().unwrap().is_none());
    verify(repo, &binding, result, sends.load(Ordering::SeqCst));
    view
}
fn verify(repo: &Repo, b: &Binding, result: Result<Start, Error>, sends: usize) {
    let log = writer(repo, b);
    let entries = log.since(0).unwrap();
    let observations: Vec<_> = entries
        .iter()
        .filter_map(|e| match &e.action {
            Action::Observe {
                content, failed, ..
            } => Some((content.as_str(), *failed)),
            _ => None,
        })
        .collect();
    assert_eq!(observations, [("E_ZERO reference", false)]);
    if repo.stop.is_cancelled() {
        assert!(
            matches!(result,Ok(Start::Finished(r)) if r.exit==Exit::Failed(Failure::Cancelled))
        );
        assert_eq!(sends, 1);
    } else {
        assert!(matches!(result,Ok(Start::Finished(r)) if r.exit==Exit::Complete && r.tools==1));
        assert_eq!(sends, 2);
    }
}
#[tokio::test(flavor = "current_thread")]
async fn full_inventory_rebind_cancel_and_recover() {
    let repo = Repo::new();
    let mut q = repo.open(super::SCAN + 7 * super::FILE + 4);
    let report = accepted(&mut q);
    let windows = [authorize(&q, &report.files()[0])];
    let grants = [grant("info.rs")];
    let names: Vec<_> = (0..123).map(|i| format!("tool{i}")).collect();
    let old = {
        let mut p = q
            .select(&windows, Some((&grants, registry(&names))))
            .unwrap();
        exercise(&repo, &mut p, None).await
    };
    {
        let mut p = q
            .select(&windows, Some((&grants, registry(&names))))
            .unwrap();
        exercise(&repo, &mut p, Some(&old)).await;
    }
    assert!(repo.stop.is_cancelled());
    assert_eq!(q.remaining(), 0);
    assert!(matches!(
        q.locate(),
        Err(loushang::hosting::Error::Cancelled)
    ));
    drop(q);
    drop(repo.task);
    repo.roots.try_release().map_err(|(e, _)| e).unwrap();
    repo.root.close().unwrap();
}
