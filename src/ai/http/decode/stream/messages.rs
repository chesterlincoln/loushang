//! The wire tag determines eligible fields exactly once. Only Decoder retains state.
use super::*;

enum Message<'a> {
    Ping,
    Begin(&'a Value),
    Open(u32, &'a Value),
    Append(u32, &'a Value),
    Close(u32),
    Finish(&'a Value, &'a Value),
    End,
}

impl<'a> Message<'a> {
    fn read(v: &'a Value) -> Result<Self> {
        match v["type"].as_str() {
            Some("ping") => control::envelope(v, &[]).map(|()| Self::Ping),
            Some("message_start") => {
                Self::checked(v, &["type", "message"], Self::Begin(&v["message"]))
            }
            Some("content_block_start") => Self::open(v),
            Some("content_block_delta") => Self::append(v),
            Some("content_block_stop") => Self::close(v),
            Some("message_delta") => Self::checked(
                v,
                &["type", "delta", "usage"],
                Self::Finish(&v["delta"], &v["usage"]),
            ),
            Some("message_stop") => Self::checked(v, &["type"], Self::End),
            _ => Err(Invalid),
        }
    }

    fn checked(v: &Value, keys: &[&str], event: Self) -> Result<Self> {
        fields(v, keys)?;
        Ok(event)
    }

    fn open(v: &'a Value) -> Result<Self> {
        fields(v, &["type", "index", "content_block"])?;
        Ok(Self::Open(index(&v["index"])?, &v["content_block"]))
    }

    fn append(v: &'a Value) -> Result<Self> {
        fields(v, &["type", "index", "delta"])?;
        Ok(Self::Append(index(&v["index"])?, &v["delta"]))
    }

    fn close(v: &Value) -> Result<Self> {
        fields(v, &["type", "index"])?;
        Ok(Self::Close(index(&v["index"])?))
    }
}

fn part<'a>(d: &'a Value, key: &str) -> Result<&'a Value> {
    fields(d, &["type", key])?;
    string(&d[key])?;
    Ok(&d[key])
}

impl Decoder<'_> {
    pub(super) async fn message_frame(&mut self, v: &Value) -> Result<bool> {
        use Message::*;
        match Message::read(v)? {
            Ping => Ok(()),
            Begin(body) => self.begin_message(body).await,
            Open(i, block) => self.open_block(i, block).await,
            Append(i, delta) => self.append_block(i, delta).await,
            Close(i) => self.close_block(i).await,
            Finish(delta, usage) => self.finish_message(delta, usage).await,
            // 只有 finish_message 在所有块已关闭时写入 stop，之后禁止再开块。
            // end 要求已有 stop，故只收到 message_stop 不能完成调用。
            End => return self.end().await.map(|()| true),
        }
        .map(|()| false)
    }

    async fn begin_message(&mut self, body: &Value) -> Result {
        if self.started {
            return Err(Invalid);
        }
        messages_header(body, true)?;
        self.started = true;
        self.usage(&body["usage"]).await
    }

    async fn open_block(&mut self, i: u32, block: &Value) -> Result {
        if !self.started || self.stop.is_some() || !self.seen_blocks.insert(i) {
            return Err(Invalid);
        }
        self.blocks.insert(i, string(&block["type"])?.into());
        self.anthropic_block(i, block, true).await
    }

    async fn append_block(&mut self, i: u32, d: &Value) -> Result {
        let kind = self.blocks.get(&i).map(String::as_str);
        let tag = string(&d["type"])?;
        match (kind, tag) {
            (Some("thinking"), "thinking_delta") => self.text(part(d, "thinking")?, true).await,
            (Some("text"), "text_delta") => self.text(part(d, "text")?, false).await,
            (Some("tool_use"), "input_json_delta") => self.append_arguments(i, d).await,
            (Some("thinking"), "signature_delta") => part(d, "signature").map(|_| ()),
            _ => Err(Invalid),
        }
    }

    async fn append_arguments(&mut self, i: u32, d: &Value) -> Result {
        fields(d, &["type", "partial_json"])?;
        self.arguments(i, string(&d["partial_json"])?).await
    }

    async fn close_block(&mut self, i: u32) -> Result {
        self.blocks.remove(&i).ok_or(Invalid)?;
        if self.tools.contains(&i) && !self.fragments.contains_key(&i) {
            self.arguments(i, "{}").await?;
        }
        Ok(())
    }

    async fn finish_message(&mut self, d: &Value, usage: &Value) -> Result {
        if !self.started || !self.blocks.is_empty() || self.stop.is_some() {
            return Err(Invalid);
        }
        fields(d, &["stop_reason", "stop_sequence"])?;
        check_sequence(d)?;
        self.stop = Some(stop(Anthropic, &d["stop_reason"])?);
        self.usage(usage).await
    }
}
