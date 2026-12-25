//! Scripted protocol adapter for reproducible interface exercises. No model traffic.
use loushang::ai::*;
use serde_json::{Value, json};
use std::{fs, path::Path, time::Duration};

const FIX: &str = "def add(a, b):\n    return a + b\n";
pub fn create(path: &Path) -> super::launcher::Result<()> {
    fs::create_dir(path)?;
    fs::write(
        path.join("addition.py"),
        "def add(a, b):\n    return a - b\n",
    )?;
    fs::write(
        path.join("test_addition.py"),
        "from addition import add\nassert add(2, 3) == 5, 'expected 5'\nassert add(-4, 2) == -2\nprint('2 checks passed')\n",
    )?;
    println!(
        "已创建合成仓库。下一步运行 loushang cli --root {:?} --exercise",
        path
    );
    Ok(())
}
pub struct Local;
#[async_trait::async_trait]
impl Adapter for Local {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        let messages = &r.context.messages;
        let index = messages
            .iter()
            .rposition(|m| matches!(m, Message::User(_)))
            .ok_or(CallError::InvalidInput)?;
        let Message::User(prompt) = &messages[index] else {
            return Err(CallError::InvalidInput);
        };
        let calls: Vec<_> = messages[index..]
            .iter()
            .filter_map(|m| {
                if let Message::Tool {
                    content, failed, ..
                } = m
                {
                    Some((content, *failed))
                } else {
                    None
                }
            })
            .collect();
        let read = if r.context.tools.iter().any(|t| t.name == "inspect_source") {
            "inspect_source"
        } else {
            "read"
        };
        let write = json!(["write",{"path":"addition.py","text":FIX}]);
        Ok(match calls.as_slice() {
            [] if prompt.contains("慢响应") => json!("slow"),
            [] => json!([read,{"path":"addition.py"}]),
            [_] => json!(["verify", {}]),
            [_, (s, true)] if s.contains("\"event\":\"Checked\"") => write,
            [_, (_, false)] => json!("现有断言已通过，没有改动文件。"),
            [_, _, (s, true)] if s.contains("拒绝") && prompt.contains("再申请") => write,
            [_, _, .., (s, false)] if s.contains("\"event\":\"Written\"") => json!(["verify", {}]),
            [_, _, .., (s, true)] if s.contains("拒绝") => {
                json!("已拒绝。需要重试时请发送新任务。")
            }
            [_, _, .., (_, false)] => json!("原有两个断言均已通过。请复核 addition.py 的差异。"),
            _ => json!("本轮没有得到通过结果，请检查记录。"),
        })
    }
    async fn send(&self, v: &Value, out: &Output) -> Result<(), CallError> {
        if let Some(s) = v.as_str() {
            if s == "slow" {
                tokio::time::sleep(Duration::from_secs(20)).await;
            }
            for ch in s.chars() {
                out.emit(Part::Text(ch.to_string())).await?;
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            return out.emit(Part::End(Stop::Complete)).await;
        }
        let name = v[0].as_str().ok_or(CallError::InvalidInput)?;
        out.emit(Part::Text(format!("练习 · 请求 {name}"))).await?;
        out.emit(Part::ToolStart {
            index: 0,
            name: name.into(),
            id: uuid::Uuid::new_v4().to_string(),
        })
        .await?;
        out.emit(Part::Arguments {
            index: 0,
            fragment: v[1].to_string(),
        })
        .await?;
        out.emit(Part::End(Stop::ToolUse)).await
    }
}
