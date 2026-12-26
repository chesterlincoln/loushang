//! 只在临时工程读取一个已许可文件，并对真实工具表做离线协议预检。
use loushang::{
    ai::{self, Adapter, Catalog, Context, Generation, HttpAdapter, ToolCall},
    harness::{
        Binding, Session,
        plugins::{assembly::Reject, manifest::Directory},
    },
    hosting::{Command, Grant, Workspace},
    production::coding::extensions::{Error, Host},
};
use serde_json::json;
use std::{fs, time::Duration};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("source.rs"), "fn main() {}")?;
    fs::write(dir.path().join("reader.json"), br#"{"version":1,"id":"reader","capabilities":[{"name":"inspect_source","operation":"read","description":"Inspect"}]}"#)?;
    let root = Directory::open(dir.path())?;
    let approved = root.inspect("reader.json")?;
    // 此只读示例的批准依据是预先核准的原件，命令占位符不会运行。
    if approved.revision().digest
        != "42f18ec69a1e0af2be34ff2791e1fde398044d53086faf3f8731b2b68fc55391"
    {
        return Err("原件变更，请重新审查".into());
    }
    let workspace = Workspace::open(
        dir.path(),
        vec![Grant {
            path: "source.rs".into(),
            writable: false,
        }],
        Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: Duration::from_secs(1),
        },
    )?;
    let catalog = Catalog::builtin()?;
    let model = catalog.resolve("deepseek/deepseek-v4-pro")?;
    let binding = Binding {
        session: "demo".into(),
        workspace: workspace.identity().into(),
        model: model.id().to_string(),
        product: "coding.repair.v1".into(),
    };
    let state = tempfile::Builder::new()
        .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700))
        .tempdir()?;
    let session = Session::open(state.path(), binding)?;
    let (mut host, access) = Host::open(workspace, session.binding().clone(), "operator")?;
    // 实际服务应持续持有写者权限，保存发起时的票据直到本人回答。
    let ticket = host.propose(
        &access,
        vec![root.inspect("reader.json")?],
        Duration::from_secs(30),
    )?;
    let plan = host.review(&access, &ticket)?;
    assert!(plan.replaced().is_empty());
    let grant = plan.grant(approved.source(), approved.revision(), &["read"])?;
    let adapter = HttpAdapter::api_key(model, "offline-preview")?;
    host.accept(&access, &ticket, vec![grant], |b, _, tools| {
        if b != session.binding() || b.model != model.id().to_string() {
            return Err(Reject::Product);
        }
        let mut context = Context::user("Inspect source.rs");
        context.tools = tools.to_vec();
        adapter
            .prepare(ai::Request {
                model,
                context: &context,
                generation: &Generation::default(),
                streaming: false,
                schema: None,
            })
            .map(|_| ())
            .map_err(|_| Reject::Product)
    })?;
    let offer = host.offer(&access)?;
    let call = || ToolCall {
        id: "call_1".into(),
        name: "inspect_source".into(),
        arguments: json!({"path":"source.rs"}),
    };
    let read = host.prepare_read(&access, &offer, call())?;
    assert_eq!(host.read(&access, read)?, "fn main() {}");
    println!(
        "离线预检通过，{} 个工具，已读取获准的 source.rs",
        offer.tools().len()
    );
    let next = host.transfer(&access, "operator")?;
    assert_eq!(
        host.prepare_read(&next, &offer, call()).err(),
        Some(Error::Stale)
    );
    assert!(host.composition(&next)?.is_empty());
    println!("同名接管已清空别名，旧工具快照失效");
    Ok(())
}
