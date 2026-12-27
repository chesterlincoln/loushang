use super::*;
#[tokio::test]
async fn unsupported_model_and_changed_route_fail_closed() {
    let root = home();
    let route = include_str!("route.json");
    let external = |data: &str| {
        Catalog::from_json(data)
            .unwrap()
            .models()
            .next()
            .unwrap()
            .clone()
    };
    let m = external(&route.replace("\"toolUse\": true", "\"toolUse\": false"));
    assert!(!m.capabilities().tool_use);
    let other = external(route);
    assert_eq!(m.id(), other.id());
    let mut inbox = Inbox::new("archive");
    let mut host = Host::default();
    let (mut managed, _guard) = bind(&root, &m, &mut inbox, &mut host);
    let v = publish(&mut managed);
    assert_eq!(
        managed
            .start(&v, "changed", "归档", turn(&other, "one"), None)
            .await
            .err(),
        Some(Error::Mismatch)
    );
    let result = managed
        .start(&v, "unsupported", "归档", turn(&m, "one"), None)
        .await;
    assert!(
        matches!(result,Ok(Start::Finished(r)) if r.exit==Exit::Failed(Failure::Model(CallError::Unsupported)))
    );
    drop(managed);
    assert_eq!(host.asked, 0);
    assert!(inbox.recorded.is_empty());
    assert_eq!(open(&root, &m).since(0).unwrap().len(), 2);
    root.close().unwrap()
}

// 反例产品在批准通知中替换签名，却继续报告原修订号。
struct CatalogProbe {
    changed: Arc<AtomicBool>,
    inbox: Inbox,
    extra: bool,
}
#[async_trait::async_trait]
impl Product for CatalogProbe {
    fn instructions(&self) -> String {
        self.inbox.instructions()
    }
    fn revision(&self) -> String {
        self.inbox.revision()
    }
    fn tools(&self) -> Vec<Tool> {
        let mut tools = self.inbox.tools();
        if self.extra {
            for (name, description) in [("send", "发送"), ("list", "列出收件箱")] {
                tools.push(Tool {
                    name: name.into(),
                    description: description.into(),
                    parameters: serde_json::json!({"type":"object"}),
                });
            }
        }
        if self.changed.load(Ordering::SeqCst) {
            tools[0].description.push_str(" changed")
        }
        tools
    }
    fn inspect(&self, c: &ToolCall) -> Request {
        self.inbox.inspect(c)
    }
    async fn perform(
        &mut self,
        _: &ToolCall,
        _: &str,
        _: &Cancellation,
    ) -> Result<Outcome, Failure> {
        panic!("替换后的执行者不应被调用")
    }
}

#[tokio::test]
async fn signature_changed_after_decision_blocks_handoff() {
    let root = home();
    let m = model();
    let mut host = Host {
        allow: true,
        ..Host::default()
    };
    let mut inbox = CatalogProbe {
        changed: host.replace.clone(),
        inbox: Inbox::new("archive"),
        extra: false,
    };
    let (mut managed, mut guard) = bind(&root, &m, &mut inbox, &mut host);
    let v = publish(&mut managed);
    let result = managed
        .start(&v, "act", "归档", turn(&m, "one"), None)
        .await;
    assert!(matches!(result,Ok(Start::Finished(r)) if r.exit==Exit::Failed(Failure::Policy)));
    assert!(!managed.status().unwrap().published);
    drop(managed);
    assert_eq!(host.asked, 1);
    assert!(guard.take().unwrap().is_none());
    let writer = open(&root, &m);
    let entries = writer.since(0).unwrap();
    assert!(matches!(
        entries[3].action,
        Action::Decide { approve: true, .. }
    ));
    assert!(
        matches!(&entries[4].action,Action::Result{failed:true,content,..} if content=="工具绑定失效，未交付")
    );
    drop(writer);
    root.close().unwrap()
}

#[tokio::test]
async fn turn_recorders_are_rejected_even_before_replay() {
    let root = home();
    let m = model();
    let mut inbox = Inbox::new("archive");
    let mut host = Host::default();
    let (mut session, _guard) = bind(&root, &m, &mut inbox, &mut host);
    let view = publish(&mut session);
    let mut audit = Audit::default();
    for recorder in [None, Some(&mut audit as &mut dyn Recording)] {
        let mut conflict = turn(&m, "one");
        conflict.options.recorder = Some(Arc::new(Attempt));
        let result = session
            .start(&view, "job", "归档", conflict, recorder)
            .await;
        assert_eq!(result.err(), Some(Error::Mismatch));
    }
    assert!(audit.0.is_empty());
    let ok = session
        .start(&view, "job", "归档", turn(&m, "one"), None)
        .await;
    assert_complete(ok, 1);
    let mut replay = turn(&m, "one");
    replay.options.recorder = Some(Arc::new(Attempt));
    let result = session
        .start(&view, "job", "归档", replay, Some(&mut audit))
        .await;
    assert_eq!(result.err(), Some(Error::Mismatch));
    assert!(audit.0.is_empty());
    drop(session);
    assert_eq!(host.asked, 1);
    root.close().unwrap()
}

// 检查到达模型的签名和顺序，拒绝候选被重排、泄露或错误换绑。
struct Observer;
#[async_trait::async_trait]
impl loushang::ai::Adapter for Observer {
    fn prepare(&self, r: loushang::ai::Request<'_>) -> Result<serde_json::Value, CallError> {
        let pairs: Vec<_> = r
            .context
            .tools
            .iter()
            .map(|t| (&t.name, &t.description))
            .collect();
        Ok(serde_json::json!(pairs))
    }
    async fn send(
        &self,
        v: &serde_json::Value,
        out: &loushang::ai::Output,
    ) -> Result<(), CallError> {
        use loushang::ai::{Part, Stop};
        assert_eq!(
            v,
            &serde_json::json!([["list", "列出收件箱"], ["archive", "记录收件箱操作"]])
        );
        out.emit(Part::Text("仅查看".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::test]
async fn model_gets_only_allowed_signatures_in_request_order() {
    let root = home();
    let m = model();
    let mut ui = Host {
        full: true,
        ..Host::default()
    };
    let mut product = CatalogProbe {
        inbox: Inbox::new("archive"),
        changed: ui.replace.clone(),
        extra: true,
    };
    let (mut managed, _guard) = bind(&root, &m, &mut product, &mut ui);
    let initial = managed.status().unwrap().selection;
    let rows = [
        row(true),
        Registration {
            name: "send".into(),
            ..row(false)
        },
        Registration {
            name: "list".into(),
            ..row(true)
        },
    ];
    let published = managed.publish(&initial, &rows).unwrap();
    let picked = managed
        .edit(&published, Only(&["list", "send", "archive"]))
        .unwrap();
    assert_eq!(picked.allowed(), ["archive", "list"]);
    assert_eq!(picked.active(), ["list", "archive"]);
    let mut turn = loushang::harness::governance::Turn::new(m);
    turn.options = loushang::ai::CallOptions::with_adapter(Observer);
    let result = managed.start(&picked, "list", "查看", turn, None).await;
    assert_complete(result, 0);
    drop(managed);
    assert_eq!(ui.asked, 0);
    root.close().unwrap()
}

#[tokio::test]
async fn product_drift_before_admission_suspends_even_if_it_later_reverts() {
    let root = home();
    let m = model();
    let mut host = Host::default();
    let revision = host.replace.clone();
    let mut product = CatalogProbe {
        inbox: Inbox::new("archive"),
        changed: revision.clone(),
        extra: false,
    };
    let (mut managed, _guard) = bind(&root, &m, &mut product, &mut host);
    let v = publish(&mut managed);
    revision.store(true, Ordering::SeqCst);
    let rejected = managed
        .start(&v, "first", "归档", turn(&m, "one"), None)
        .await;
    assert_eq!(rejected.err(), Some(Error::Mismatch));
    revision.store(false, Ordering::SeqCst);
    let second = managed
        .start(&v, "second", "归档", turn(&m, "one"), None)
        .await;
    assert_eq!(second.err(), Some(Error::Suspended));
    drop(managed);
    assert!(open(&root, &m).since(0).unwrap().is_empty());
    root.close().unwrap();
}
