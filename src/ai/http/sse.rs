//! Byte-oriented SSE framing, independent of socket reads and UTF-8 boundaries.
use super::CallError;

#[derive(Default)]
pub(super) struct Frames {
    line: Vec<u8>,
    data: String,
    cr: bool,
}

impl Frames {
    pub fn push(&mut self, b: u8) -> Result<Option<String>, CallError> {
        if std::mem::take(&mut self.cr) && b == b'\n' {
            return Ok(None);
        }
        if self.data.len() + self.line.len() > 1024 * 1024 {
            return Err(CallError::Limit);
        }
        if b != b'\r' && b != b'\n' {
            self.line.push(b);
            return Ok(None);
        }
        self.cr = b == b'\r';
        let line = std::str::from_utf8(&self.line).map_err(|_| CallError::Protocol)?;
        if line.is_empty() && !self.data.is_empty() {
            self.data.pop();
            return Ok(Some(std::mem::take(&mut self.data)));
        }
        if let Some(data) = line.strip_prefix("data:") {
            self.data.push_str(data.strip_prefix(' ').unwrap_or(data));
            self.data.push('\n');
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
                frames.push(data);
            }
        }
        assert_eq!(frames, ["你好\n第二行", "[DONE]"]);
    }
}

#[test]
fn oversize_frame_is_rejected() {
    let mut frames = Frames::default();
    for _ in 0..=1024 * 1024 {
        frames.push(b'a').unwrap();
    }
    assert_eq!(frames.push(b'\n'), Err(CallError::Limit));
}
