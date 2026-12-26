//! 离线检查待发送的图文。两个目的地均由调用者指定，仅预览，不重试或授权。
use loushang::ai::{
    Adapter, CallError, Catalog, Content, Context, Generation, HttpAdapter, Message, Request,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::builtin()?;
    let context = Context {
        messages: vec![Message::UserContent(vec![
            Content::Text("这张图有几个像素？".into()),
            Content::Image {
                media_type: "image/gif".into(),
                bytes: b"GIF89a\x01\0\x01\0\x80\0\0\0\0\0\xff\xff\xff,\0\0\0\0\x01\0\x01\0\0\x02\x02D\x01\0;".to_vec(),
            },
        ])],
        ..Context::default()
    };
    for id in ["deepseek/deepseek-v4-pro", "dashscope/qwen4-max"] {
        let model = catalog.resolve(id)?;
        let adapter = HttpAdapter::api_key(model, "preview-only")?;
        match adapter.prepare(Request {
            model,
            context: &context,
            generation: &Generation::default(),
            streaming: false,
            schema: None,
        }) {
            Ok(_) => println!("{id} 可构造图文报文，发送前还需确认服务支持格式与授权"),
            Err(CallError::Unsupported) => println!("{id} 不支持本次请求，保留图片待选择"),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
