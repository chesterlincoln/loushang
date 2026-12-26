//! Trusted in-process boundary shared by the browser and desktop window.
use crate::launcher::{Info, Result};
use loushang::{
    apphost::{Client, Error, Phase},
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
    let fresh = match req {
        Request::Send { id, text } => c.send(&id, &text)?,
        Request::Approve { id, allow } => c.approve(id, allow)?,
        Request::Cancel {} => {
            c.cancel()?;
            true
        }
        Request::Resolve { text } => {
            c.resolve(&text)?;
            true
        }
        Request::View { after } => {
            let v = c.view(after)?;
            let (phase, proposal) = match v.phase {
                Phase::Idle => ("idle", None),
                Phase::Running => ("running", None),
                Phase::Pending(n) => ("pending", Some(n)),
                Phase::Stopping => ("stopping", None),
                Phase::Unresolved => ("unresolved", None),
                Phase::Fault => ("fault", None),
                Phase::Closed => ("closed", None),
            };
            let work = match v.work.stage {
                Stage::Verified => format!(
                    "修复已验证 · 基线 #{} · 复测 #{}",
                    v.work.baseline.unwrap_or_default(),
                    v.work.check.unwrap_or_default()
                ),
                Stage::Stale => "文件已变，验证已失效".to_owned(),
                Stage::Changed => "已修改，尚未验证".to_owned(),
                Stage::Open => String::new(),
            };
            let lines: Vec<_> = v
                .lines
                .into_iter()
                .map(|l| {
                    let mut body = l.text;
                    if matches!(l.kind.as_str(), "result" | "failed")
                        && let Ok(value) = serde_json::from_str::<Value>(&body)
                    {
                        if let Some(diff) = value["diff"].as_str() {
                            body = format!("已写入\n{diff}")
                        } else if let Some(output) = value["output"].as_str() {
                            body = output.into()
                        }
                    }
                    json!({"sequence":l.sequence,"kind":l.kind,"text":safe(&body)})
                })
                .collect();
            return Ok(json!({
                "phase":phase,"proposal":proposal,"noteRecorded":v.note_recorded,"work":work,"verified":v.work.stage==Stage::Verified,
                "status":safe(&v.status),"owner":v.owner,"cursor":v.cursor,"lines":lines,
                "draft":safe(&v.draft),"preview":v.preview.as_deref().map(safe),
                "session":safe(&info.session),"model":safe(&info.model),"root":safe(&info.root),
                "files":info.files.iter().map(|s|safe(s)).collect::<Vec<_>>(),"command":safe(&info.command),
                "plugin":safe(&info.plugin),"privacy":safe(&info.privacy)
            }));
        }
    };
    Ok(json!({"fresh":fresh}))
}

pub async fn run(c: Client, info: Info, gui: bool) -> Result<bool> {
    #[cfg(not(feature = "desktop"))]
    if gui {
        return Err("请用 cargo build --locked --features desktop 构建桌面版".into());
    }
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let host = socket.local_addr()?.to_string();
    let code = Uuid::new_v4().to_string();
    let url = format!("http://{host}/#{code}");
    let hub = Arc::new(http::Hub::new(host, code, c, info));
    let server = tokio::spawn(http::serve(socket, hub));
    let result = if gui {
        #[cfg(feature = "desktop")]
        {
            desktop::show(&url)
        }
        #[cfg(not(feature = "desktop"))]
        {
            Err("桌面特性未启用".into())
        }
    } else {
        println!("{url}");
        println!("请在两分钟内打开上方私有链接，仅可使用一次。Ctrl+C 停止服务。");
        tokio::signal::ctrl_c().await.map_err(Into::into)
    };
    server.abort();
    let _ = server.await;
    result.map(|()| true)
}
