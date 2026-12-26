//! Read-only checks shared by public SDK calls and direct HTTP previews.
use super::{CallError, Content, Context, Message, Model};
use crate::ai::{Capabilities, Modality};
use CallError::{InvalidInput as Invalid, Limit, Unsupported};

const MIB: usize = 1024 * 1024;

struct Budget<'a> {
    caps: &'a Capabilities,
    bytes: usize,
    items: usize,
}

impl Budget<'_> {
    fn text(&mut self, s: &str) -> Result<(), CallError> {
        if s.is_empty() {
            return Err(Invalid);
        }
        if !self.caps.input.contains(&Modality::Text) {
            return Err(Unsupported);
        }
        self.bytes = self.bytes.checked_sub(s.len()).ok_or(Limit)?;
        Ok(())
    }

    fn parts(&mut self, parts: &[Content], assistant: bool) -> Result<(), CallError> {
        self.items = self.items.checked_sub(parts.len()).ok_or(Limit)?;
        for part in parts {
            match part {
                Content::Text(text) if !assistant => self.text(text)?,
                Content::Image { media_type, bytes } => self.media(media_type, bytes, true)?,
                Content::Attachment { media_type, bytes } if !assistant => {
                    self.media(media_type, bytes, false)?
                }
                Content::Text(_) | Content::Attachment { .. } => return Err(Invalid),
            }
        }
        Ok(())
    }

    fn media(&mut self, mime: &str, bytes: &[u8], image: bool) -> Result<(), CallError> {
        if !valid_media(mime, bytes, image) {
            return Err(Invalid);
        }
        let supported = if image {
            self.caps.input.contains(&Modality::Image)
        } else {
            self.caps.attachment
        };
        if !supported {
            return Err(Unsupported);
        }
        if bytes.len() > 8 * MIB {
            return Err(Limit);
        }
        self.bytes = self.bytes.checked_sub(bytes.len()).ok_or(Limit)?;
        Ok(())
    }
}

fn valid_media(mime: &str, bytes: &[u8], image: bool) -> bool {
    !bytes.is_empty()
        && mime.len() <= 255
        && mime.split_once('/').is_some_and(|(kind, subtype)| {
            valid_token(kind) && valid_token(subtype) && kind.eq_ignore_ascii_case("image") == image
        })
}

// Restricted to unparameterized media types safe to embed in a data URI.
fn valid_token(value: &str) -> bool {
    value.len() <= 127
        && value
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".+-_".contains(&b))
}

pub(in crate::ai) fn check_content(model: &Model, ctx: &Context) -> Result<(), CallError> {
    if ctx.messages.is_empty() {
        return Err(Invalid);
    }
    let mut budget = Budget {
        caps: model.capabilities(),
        bytes: 16 * MIB,
        items: 65536usize.checked_sub(ctx.messages.len()).ok_or(Limit)?,
    };
    if let Some(system) = &ctx.system {
        budget.text(system)?;
    }
    for message in &ctx.messages {
        match message {
            Message::AssistantText(text) | Message::User(text) => budget.text(text)?,
            Message::UserContent(parts) => {
                if parts.is_empty() {
                    return Err(Invalid);
                }
                budget.parts(parts, false)?;
            }
            Message::Assistant(reply) => {
                if !reply.text.is_empty() {
                    budget.text(&reply.text)?;
                } else if reply.images.is_empty() && reply.calls.is_empty() {
                    return Err(Invalid);
                }
                budget.parts(&reply.images, true)?;
            }
            Message::Tool { content, .. } => {
                if !content.is_empty() {
                    budget.text(content)?;
                }
            }
        }
    }
    Ok(())
}

/// Output capabilities for one frozen binding, independent of input modalities.
pub(super) struct OutputMedia {
    pub(super) text: bool,
    pub(super) image: bool,
}
impl OutputMedia {
    pub(super) fn for_model(model: &Model) -> Self {
        let modes = &model.capabilities().output;
        Self {
            text: modes.contains(&Modality::Text),
            image: modes.contains(&Modality::Image),
        }
    }
    /// False keeps an empty text heartbeat internal on non-text models.
    pub(super) fn check(&self, part: &super::Part) -> Result<bool, CallError> {
        use super::Part;
        match part {
            Part::Image(Content::Image { media_type, bytes })
                if self.image && valid_media(media_type, bytes, true) =>
            {
                Ok(true)
            }
            Part::Image(_) => Err(CallError::Protocol),
            Part::Text(text) if !self.text && text.is_empty() => Ok(false),
            Part::Text(_) if !self.text => Err(CallError::Protocol),
            _ => Ok(true),
        }
    }
}
