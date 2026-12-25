//! Minimal one-shot MCP client, limited to one named, single-question tool.
use super::Profile;
use loushang::ai::CallError::{self, Protocol, Unavailable};
use serde_json::{Value, json};
use std::process::Stdio;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{ChildStdin, ChildStdout, Command},
};

const VERSION: &str = "2025-06-18";
const LIMIT: u64 = 1024 * 1024;

struct Channel {
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}
impl Channel {
    async fn write(&mut self, msg: Value) -> Result<(), CallError> {
        let mut bytes = msg.to_string().into_bytes();
        if bytes.len() >= LIMIT as usize {
            return Err(CallError::Limit);
        }
        bytes.push(b'\n');
        self.input.write_all(&bytes).await.map_err(|_| Unavailable)
    }
    async fn rpc(&mut self, id: u8, method: &str, params: Value) -> Result<Value, CallError> {
        self.write(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}))
            .await?;
        for _ in 0..16 {
            let mut line = Vec::new();
            (&mut self.output)
                .take(LIMIT + 1)
                .read_until(b'\n', &mut line)
                .await
                .map_err(|_| Unavailable)?;
            if line.len() > LIMIT as usize {
                return Err(CallError::Limit);
            }
            if !line.ends_with(b"\n") {
                return Err(Protocol);
            }
            let mut msg: Value = serde_json::from_slice(&line).map_err(|_| Protocol)?;
            if msg["jsonrpc"] != "2.0" {
                return Err(Protocol);
            }
            if msg.get("id").is_none()
                && msg["method"]
                    .as_str()
                    .is_some_and(|s| s.starts_with("notifications/"))
                && msg.get("error").is_none()
                && msg.get("result").is_none()
            {
                continue;
            }
            if msg["id"] != id
                || msg.get("method").is_some()
                || msg.get("error").is_some()
                || !msg["result"].is_object()
            {
                return Err(Protocol);
            }
            return Ok(msg["result"].take());
        }
        Err(CallError::Limit)
    }
    async fn query(&mut self, p: &Profile, params: &Value) -> Result<String, CallError> {
        let init = self
            .rpc(
                1,
                "initialize",
                json!({"protocolVersion":VERSION,"capabilities":{},
            "clientInfo":{"name":"loushang","version":env!("CARGO_PKG_VERSION")}}),
            )
            .await?;
        if init["protocolVersion"] != VERSION
            || !init["capabilities"]["tools"].is_object()
            || init["serverInfo"]["name"] != p.server
        {
            return Err(Protocol);
        }
        self.write(json!({"jsonrpc":"2.0","method":"notifications/initialized"}))
            .await?;
        let list = self.rpc(2, "tools/list", json!({})).await?;
        let mut matches = list["tools"]
            .as_array()
            .ok_or(Protocol)?
            .iter()
            .filter(|t| t["name"] == p.tool);
        let schema = &matches.next().ok_or(Protocol)?["inputSchema"];
        if matches.next().is_some()
            || !list["nextCursor"].is_null()
            || schema["type"] != "object"
            || schema["properties"]["question"]["type"] != "string"
            || schema["required"] != json!(["question"])
        {
            return Err(Protocol);
        }
        let response = self.rpc(3, "tools/call", params.clone()).await?;
        if response.get("isError").is_some_and(|v| v != false) {
            return Err(Unavailable);
        }
        let [block] = response["content"].as_array().ok_or(Protocol)?.as_slice() else {
            return Err(Protocol);
        };
        if block["type"] != "text" || response.get("structuredContent").is_some() {
            return Err(Protocol);
        }
        Ok(block["text"].as_str().ok_or(Protocol)?.to_owned())
    }
}

pub(super) async fn ask(p: &Profile, params: &Value) -> Result<String, CallError> {
    let key = std::env::var(&p.key_env)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or(CallError::Authentication)?;
    let mut child = Command::new(&p.command)
        .args(&p.args)
        .current_dir(&p.cwd)
        .env_clear()
        .env(&p.key_env, &key)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| Unavailable)?;
    let mut channel = Channel {
        input: child.stdin.take().ok_or(Unavailable)?,
        output: BufReader::new(child.stdout.take().ok_or(Unavailable)?),
    };
    let answer = channel.query(p, params).await?;
    drop(channel.input);
    if !child.wait().await.map_err(|_| Unavailable)?.success() {
        return Err(Unavailable);
    }
    // Fail closed if a service mistakenly echoes its credential in the payload.
    if answer.contains(&key) {
        return Err(CallError::Protocol);
    }
    Ok(answer)
}
