//! 离线预览一次采样。只在内存核对私有输入，拒绝实际发送。
use loushang::{ai::*, harness::model_input::Projection};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::{Arc, OnceLock};

struct Preview {
    approved: Model,
    captured: OnceLock<Projection>,
}

#[async_trait::async_trait]
impl Recorder for Preview {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        Err(CallError::Recording)
    }

    async fn record_attempt(
        &self,
        request: Request<'_>,
        prepared: Prepared<'_>,
    ) -> Result<(), CallError> {
        if request.model != &self.approved
            || prepared.body["body"]["model"] != self.approved.upstream_id()
        {
            return Err(CallError::Recording);
        }
        let input = Projection::capture(request, prepared).map_err(|_| CallError::Recording)?;
        self.captured.set(input).map_err(|_| CallError::Recording)?;
        // 本例只预览。实际宿主须另行核对会话位置、许可和持久提交，确认后才可放行。
        Err(CallError::Recording)
    }
}

struct Offline(HttpAdapter);

#[async_trait::async_trait]
impl Adapter for Offline {
    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        self.0.prepare(request)
    }

    async fn send(&self, _: &Value, _: &Output) -> Result<(), CallError> {
        Err(CallError::Unsupported)
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::from_json(include_str!("../data/route.json"))?;
    let model = catalog.resolve("lab/editor")?;
    let preview = Arc::new(Preview {
        approved: model.clone(),
        captured: OnceLock::new(),
    });
    let mut options = CallOptions::with_adapter(Offline(HttpAdapter::api_key(model, "offline")?));
    options.recorder = Some(preview.clone());
    match complete(model, Context::user("请核对标题"), options).await {
        Err(CallError::Recording) => (),
        Err(error) => return Err(error.into()),
        Ok(_) => return Err("预览未阻止发送".into()),
    }
    let input = preview.captured.get().ok_or("未捕获请求")?;
    let logical: [u8; 32] = Sha256::digest(input.logical()).into();
    let prepared: [u8; 32] = Sha256::digest(input.prepared()).into();
    if logical != input.logical_digest() || prepared != input.prepared_digest() {
        return Err("输入摘要不匹配".into());
    }
    println!(
        "第 {} 次尝试的两份输入已在内存中核对，未发送",
        input.attempt()
    );
    Ok(())
}
