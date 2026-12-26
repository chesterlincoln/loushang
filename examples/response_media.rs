//! Validate declared media before preview. Decoding the image is a separate step.
use loushang::ai::*;
use serde_json::{Value, json};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut source: Value = serde_json::from_str(include_str!("../data/lab.json"))?;
    source["bindings"][0]["capabilities"]["output"] = json!(["image"]);
    let catalog = Catalog::from_json(&source.to_string())?;
    let model = catalog.resolve("lab/writer")?;
    for empty in [false, true] {
        let options = CallOptions::with_adapter(Picture { empty });
        let mut events = stream(model, Context::user("生成预览"), options).await?;
        while let Some(event) = events.next().await {
            if let Event::Image(_) = event {
                println!("收到候选图片，等待整体确认和解码检查。");
            }
        }
        match events.finish().await {
            Err(CallError::Protocol) => println!("响应格式错误，没有可保存的图片。"),
            Err(error) => return Err(error.into()),
            Ok(reply) => println!("需安全解码的图片数 {}", reply.images.len()),
        }
    }
    Ok(())
}

struct Picture {
    empty: bool,
}
#[async_trait::async_trait]
impl Adapter for Picture {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        // A one-pixel GIF, or an invalid empty payload.
        let bytes = if self.empty {
            vec![]
        } else {
            b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff,\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02D\x01\x00;".to_vec()
        };
        out.emit(Part::Image(Content::Image {
            media_type: "image/gif".into(),
            bytes,
        }))
        .await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}
