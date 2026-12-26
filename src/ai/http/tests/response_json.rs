use super::*;

#[tokio::test]
async fn reject_duplicates_before_projection_or_reserialization() {
    for api in [Anthropic, Chat, Responses] {
        for streaming in [true, false] {
            let m = model(api);
            let mut ctx = Context::user("read");
            ctx.tools.push(Tool {
                name: "read".into(),
                description: "read".into(),
                parameters: json!({"type":"object","required":["path"]}),
            });
            let data = tool_result(api, streaming);
            let bad = if !streaming && api == Anthropic {
                data.replace(r#""path":"#, r#""pa\u0074h":"hidden","path":"#)
            } else {
                data.replacen('{', r#"{"unused":{"a":0,"a":0},"#, 1)
            };
            assert_ne!(data, bad);
            let (a, peer) = server(&m, "200 OK", bad);
            let opts = CallOptions::with_adapter(a);
            let reply = if streaming {
                stream(&m, ctx, opts).await.unwrap().finish().await
            } else {
                complete(&m, ctx, opts).await
            };
            peer.join().unwrap();
            assert_eq!(
                reply,
                Err(CallError::Protocol),
                "{api:?} stream={streaming}"
            );
        }
    }
}

#[tokio::test]
async fn too_deep_even_in_an_unused_wire_field() {
    let m = model(Chat);
    for streaming in [false, true] {
        let deep = format!("{}0{}", "[".repeat(95), "]".repeat(95));
        let data = tool_result(Chat, streaming).replacen('{', &format!(r#"{{"unused":{deep},"#), 1);
        let (a, peer) = server(&m, "200 OK", data);
        let opts = CallOptions::with_adapter(a);
        let ctx = Context::user("read");
        let result = if streaming {
            stream(&m, ctx, opts).await.unwrap().finish().await
        } else {
            complete(&m, ctx, opts).await
        };
        peer.join().unwrap();
        assert_eq!(result, Err(CallError::Limit));
    }
}
