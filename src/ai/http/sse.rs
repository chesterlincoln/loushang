//! Byte-oriented SSE framing, independent of socket reads and UTF-8 boundaries.
use super::CallError;

const FRAME_LIMIT: usize = 1024 * 1024;

#[derive(Debug, Default, PartialEq)]
pub(super) struct Frame {
    pub name: Option<String>,
    pub data: String,
}

#[derive(Default)]
pub(super) struct Frames {
    line: Vec<u8>,
    frame: Frame,
    bytes: usize,
    cr: bool,
    started: bool,
    consumed: usize,
}

impl Frames {
    pub(super) async fn receive(
        &mut self,
        chunk: &[u8],
        decoder: &mut super::decode::Decoder<'_>,
    ) -> Result<bool, CallError> {
        // A terminal frame in the permitted prefix wins over any network tail.
        let accepted = chunk.len().min(super::RESPONSE_LIMIT - self.consumed);
        for &b in &chunk[..accepted] {
            if let Some(frame) = self.push(b)?
                && decoder.event(&frame).await?
            {
                return Ok(true);
            }
        }
        self.consumed += accepted;
        if accepted < chunk.len() {
            return Err(CallError::Limit);
        }
        Ok(false)
    }

    fn push(&mut self, b: u8) -> Result<Option<Frame>, CallError> {
        if std::mem::take(&mut self.cr) && b == b'\n' {
            return Ok(None);
        }
        let newline = matches!(b, b'\r' | b'\n');
        if !newline || !self.line.is_empty() {
            self.bytes += 1;
            if self.bytes > FRAME_LIMIT {
                return Err(CallError::Limit);
            }
        }
        if !newline {
            self.line.push(b);
            return Ok(None);
        }
        self.cr = b == b'\r';
        let mut line = std::str::from_utf8(&self.line).map_err(|_| CallError::Protocol)?;
        if !std::mem::replace(&mut self.started, true) {
            line = line.strip_prefix('\u{feff}').unwrap_or(line);
        }
        if line.is_empty() {
            self.line.clear();
            self.bytes = 0;
            let mut frame = std::mem::take(&mut self.frame);
            frame.data.pop();
            if matches!(frame.name.as_deref(), Some("" | "message")) {
                frame.name = None;
            }
            if frame.data.is_empty() {
                if frame.name.is_some() {
                    return Err(CallError::Protocol);
                }
                return Ok(None);
            }
            return Ok(Some(frame));
        }
        let (field, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "data" => {
                self.frame.data.push_str(value);
                self.frame.data.push('\n');
            }
            "event" => {
                if self.frame.name.is_some() || value == "error" {
                    return Err(CallError::Protocol);
                }
                self.frame.name = Some(value.to_owned());
            }
            _ if field.contains('\u{feff}') => return Err(CallError::Protocol),
            _ => {}
        }
        self.line.clear();
        Ok(None)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crlf_cr_utf8_multiline_and_heartbeat() {
        let mut f = Frames::default();
        let mut frames = vec![];
        for b in
            ": heartbeat\r\n\r\nevent: delta\ndata: 你好\r\ndata: 第二行\r\rdata:[DONE]\n\n".bytes()
        {
            if let Some(data) = f.push(b).unwrap() {
                frames.push(data.data);
            }
        }
        assert_eq!(frames, ["你好\n第二行", "[DONE]"]);
    }
}

#[test]
fn oversize_frame_is_rejected() {
    let mut frames = Frames::default();
    for _ in 0..1024 * 1024 {
        frames.push(b'a').unwrap();
    }
    assert_eq!(frames.push(b'\n'), Err(CallError::Limit));
}

#[test]
fn normalized_line_endings_share_the_same_budget() {
    for sep in ["\n", "\r", "\r\n"] {
        for extra in [0, 1] {
            let wire = format!("data:{}{sep}{sep}", "x".repeat(FRAME_LIMIT - 6 + extra));
            let mut frames = Frames::default();
            let mut out = None;
            let result = wire.bytes().try_for_each(|b| {
                if let Some(frame) = frames.push(b)? {
                    out = Some(frame.data.len())
                }
                Ok(())
            });
            if extra == 0 {
                assert_eq!(result, Ok(()));
                assert_eq!(out, Some(FRAME_LIMIT - 6));
            } else {
                assert_eq!(result, Err(CallError::Limit));
                assert_eq!(out, None);
            }
        }
    }
}
