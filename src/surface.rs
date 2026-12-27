//! Trusted in-process boundary shared by the browser and desktop window.
use crate::launcher::{Info, Result};
use loushang::{
    apphost::{Client, Error, Phase, View},
    clients::safe,
    harness::work::Stage,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use uuid::Uuid;

#[cfg(feature = "desktop")]
mod desktop;
mod http;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, tag = "op", rename_all = "lowercase")]
enum Request {
    View { after: u64 },
    Send { id: String, text: String },
    Approve { id: u64, allow: bool },
    Cancel {},
    Resolve { text: String },
}

fn apply(c: &Client, info: &Info, req: Request) -> std::result::Result<Value, Error> {
    match req {
        Request::Send { id, text } => c.send(&id, &text),
        Request::Approve { id, allow } => c.approve(id, allow),
        Request::Cancel {} => c.cancel().map(|()| true),
        Request::Resolve { text } => c.resolve(&text).map(|()| true),
        Request::View { after } => return c.view(after).map(|view| snapshot(view, info)),
    }
    .map(|fresh| json!({"fresh":fresh}))
}

fn phase_and_proposal(phase: Phase) -> (&'static str, Option<u64>) {
    match phase {
        Phase::Idle => ("idle", None),
        Phase::Running => ("running", None),
        Phase::Pending(n) => ("pending", Some(n)),
        Phase::Stopping => ("stopping", None),
        Phase::Unresolved => ("unresolved", None),
        Phase::Fault => ("fault", None),
        Phase::Closed => ("closed", None),
    }
}

fn snapshot(v: View, info: &Info) -> Value {
    let (phase, proposal) = phase_and_proposal(v.phase);
    let work = crate::work_summary(&v.work);
    let lines: Vec<_> = v.lines.iter().map(|line| {
        json!({"sequence":line.sequence, "kind":line.kind, "text":crate::line_body(line)})
    }).collect();
    json!({
        "phase":phase,"proposal":proposal,"noteRecorded":v.note_recorded,"work":work,"verified":v.work.stage==Stage::Verified,
        "status":safe(&v.status),"owner":v.owner,"cursor":v.cursor,"lines":lines,
        "draft":safe(&v.draft),"preview":v.preview.as_deref().map(safe),
        "session":safe(&info.session),"model":safe(&info.model),"root":safe(&info.root),
        "files":info.files.iter().map(|s|safe(s)).collect::<Vec<_>>(),"command":safe(&info.command),
        "plugin":safe(&info.plugin),"privacy":safe(&info.privacy)
    })
}

fn announce(url: &str) -> Result<tokio::signal::unix::Signal> {
    let signal = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;
    crate::output(
        std::io::stdout(),
        format_args!("{url}\n请在两分钟内打开上方私有链接，仅可使用一次。Ctrl+C 停止服务。\n"),
    )?;
    Ok(signal)
}

pub async fn run(c: Client, info: Info, gui: bool) -> Result<()> {
    #[cfg(not(feature = "desktop"))]
    if gui {
        return Err("请用 cargo build --locked --features desktop 构建桌面版".into());
    }
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let host = socket.local_addr()?.to_string();
    let code = Uuid::new_v4().to_string();
    let url = format!("http://{host}/#{code}");
    let mut interrupt = if gui { None } else { Some(announce(&url)?) };
    let hub = Arc::new(http::Hub::new(host, code, c, info));
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(http::serve(socket, hub.clone(), stopped));
    let result: Result<()> = if let Some(signal) = &mut interrupt {
        signal
            .recv()
            .await
            .ok_or_else(|| "无法监听中断，请核对原会话。".into())
    } else {
        #[cfg(feature = "desktop")]
        {
            desktop::show(&url)
        }
        #[cfg(not(feature = "desktop"))]
        {
            Err("桌面特性未启用".into())
        }
    };
    let _ = stop.send(());
    crate::combine(result, drain(hub, server).await)
}

async fn drain(
    hub: Arc<http::Hub>,
    server: tokio::task::JoinHandle<Option<tokio::task::JoinHandle<()>>>,
) -> Result<()> {
    let expiry = server.await;
    let drained = tokio::task::spawn_blocking(move || hub.drain()).await;
    if let Some(task) = expiry.map_err(|_| "本地服务意外停止，请核实原会话。")? {
        task.await.map_err(|_| Error::Unavailable)?;
    }
    drained.map_err(|_| Error::Unavailable)??;
    Ok(())
}

#[test]
fn only_pending_exposes_a_proposal_number() {
    for (phase, name) in [
        (Phase::Idle, "idle"),
        (Phase::Running, "running"),
        (Phase::Stopping, "stopping"),
        (Phase::Unresolved, "unresolved"),
        (Phase::Fault, "fault"),
        (Phase::Closed, "closed"),
    ] {
        assert_eq!(phase_and_proposal(phase), (name, None));
    }
    assert_eq!(phase_and_proposal(Phase::Pending(5)), ("pending", Some(5)));
}
