//! Plan deletions against borrowed input, then apply only to owned SDK history.
use super::*;

#[derive(Default)]
pub(super) struct Removals {
    calls: HashSet<(usize, usize)>,
    results: HashSet<usize>,
}

impl Removals {
    pub fn count(&self) -> usize {
        self.calls.len() + self.results.len()
    }

    pub fn apply(self, ctx: &mut Context) -> Result<(), CallError> {
        if self.count() == 0 {
            return Ok(());
        }
        let mut index = 0;
        ctx.messages.retain_mut(|msg| {
            let position = index;
            index += 1;
            match msg {
                Message::Tool { .. } => !self.results.contains(&position),
                Message::Assistant(reply) if reply.stop == Stop::ToolUse => {
                    let mut call = 0;
                    reply.calls.retain(|_| {
                        let keep = !self.calls.contains(&(position, call));
                        call += 1;
                        keep
                    });
                    if reply.calls.is_empty() {
                        if reply.text.is_empty() && reply.images.is_empty() {
                            return false;
                        }
                        reply.stop = Stop::Complete;
                    }
                    true
                }
                _ => true,
            }
        });
        if ctx.messages.is_empty() {
            return Err(Invalid);
        }
        Ok(())
    }
}

/// Each result must belong to the immediately preceding batch. Do not
/// re-authorize or re-validate old arguments against the current tool list.
pub(super) fn plan(ctx: &Context, mode: Pairing, tool_use: bool) -> Result<Removals, CallError> {
    let mut calls = HashMap::new();
    let mut results = HashSet::new();
    let mut batch = None;
    let mut removed = Removals::default();
    let mut paired = false;
    for (index, message) in ctx.messages.iter().enumerate() {
        match message {
            Message::Assistant(reply) => {
                if (reply.stop == Stop::ToolUse) == reply.calls.is_empty() {
                    return Err(Invalid);
                }
                batch = Some(index);
                for (slot, call) in reply.calls.iter().enumerate() {
                    if call.id.trim().is_empty()
                        || !name(&call.name)
                        || !call.arguments.is_object()
                        || calls.insert(&call.id, (index, slot)).is_some()
                    {
                        return Err(Invalid);
                    }
                    removed.calls.insert((index, slot));
                }
            }
            Message::Tool { id, .. } => {
                if id.trim().is_empty() || !results.insert(id) {
                    return Err(Invalid);
                }
                if let Some(position) = calls.get(id)
                    && Some(position.0) == batch
                {
                    removed.calls.remove(position);
                    paired = true;
                } else {
                    removed.results.insert(index);
                }
            }
            _ => batch = None,
        }
    }
    if mode == Pairing::Strict && removed.count() != 0 {
        return Err(Invalid);
    }
    if paired && !tool_use {
        return Err(Unsupported);
    }
    Ok(removed)
}
