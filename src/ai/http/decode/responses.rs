//! Reconcile the redundant tool and text receipts of a single Responses call.
use super::*;

// Validate only the protocol objects we interpret. In particular, a
// tool argument string or arbitrary metadata can itself mention "refusal".
fn shape(v: &Value, allowed: &[&str]) -> Result {
    const FIELDS: [&str; 8] = [
        "response",
        "output",
        "item",
        "content",
        "summary",
        "part",
        "arguments",
        "incomplete_details",
    ];
    if !v.is_object()
        || !v["error"].is_null()
        || !v["refusal"].is_null()
        || FIELDS
            .iter()
            .any(|key| !v[*key].is_null() && !allowed.contains(key))
    {
        return Err(Invalid);
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum Layout {
    Compact,
    Bound(u32),
    Indexed,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Kind {
    Call,
    Message,
    Reasoning,
}
impl Kind {
    fn parse(item: &Value) -> Result<Self> {
        match string(&item["type"])? {
            "function_call" => Ok(Self::Call),
            "message" => Ok(Self::Message),
            "reasoning" => Ok(Self::Reasoning),
            _ => Err(Invalid),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum ItemEnd {
    Completed,
    Incomplete,
}

struct Slot {
    end: Option<ItemEnd>,
    kind: Kind,
    id: Option<String>,
    call: Option<(String, String)>,
    done: bool,
}

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
enum Channel {
    Text,
    Summary,
    Reasoning,
}

impl Channel {
    fn kind(self) -> Kind {
        if self == Self::Text {
            Kind::Message
        } else {
            Kind::Reasoning
        }
    }
    fn block(self) -> &'static str {
        match self {
            Self::Text => "output_text",
            Self::Summary => "summary_text",
            Self::Reasoning => "reasoning_text",
        }
    }
    fn read(self, block: &Value) -> Result<&str> {
        shape(block, &[])?;
        if block["type"] != self.block() {
            return Err(Invalid);
        }
        string(&block["text"])
    }

    fn field(self) -> &'static str {
        if self == Self::Summary {
            "summary"
        } else {
            "content"
        }
    }
}

#[derive(Default)]
struct Text {
    body: String,
    closed: bool,
}

#[derive(Default)]
pub(super) struct State {
    response_id: Option<String>,
    layouts: BTreeMap<Channel, Layout>,
    emitted: [String; 2],
    slots: BTreeMap<u32, Slot>,
    ids: BTreeMap<String, u32>,
    text: BTreeMap<(Option<u32>, Channel, u32), Text>,
}

fn bind(current: &mut Option<String>, raw: &Value) -> Result {
    if raw.is_null() {
        return Ok(());
    }
    let id = string(raw)?;
    if id.trim().is_empty() || id.chars().any(char::is_control) {
        return Err(Invalid);
    }
    match current {
        Some(old) if old != id => Err(Invalid),
        Some(_) => Ok(()),
        None => {
            *current = Some(id.to_owned());
            Ok(())
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Start,
    Update,
    Done,
    Snapshot,
}

impl State {
    // A consumer already saw deltas in arrival order. Do not confirm a
    // different rendering when assembling the indexed snapshot.
    fn verify_order(&self) -> Result {
        // Empty items still compete for ownership of unindexed deltas.
        // Only a matching done/snapshot may disambiguate a single item.
        for (channel, layout) in &self.layouts {
            let mut candidates = self
                .slots
                .iter()
                .filter(|(_, s)| s.kind == channel.kind())
                .map(|(index, _)| *index);
            match layout {
                Layout::Indexed => {}
                Layout::Compact if candidates.next().is_none() => {}
                Layout::Bound(index)
                    if candidates.next() == Some(*index) && candidates.next().is_none() => {}
                _ => return Err(Invalid),
            }
        }

        for (n, emitted) in self.emitted.iter().enumerate() {
            let kind = if n == 0 {
                Kind::Message
            } else {
                Kind::Reasoning
            };
            // With no indexed items there is no canonical order to compare
            // to. Keep summary and reasoning deltas in their arrival order.
            if !self.slots.values().any(|s| s.kind == kind) {
                continue;
            }
            let mut rest = emitted.as_str();
            for ((_, channel, _), text) in &self.text {
                if channel.kind() == kind {
                    rest = rest.strip_prefix(&text.body).ok_or(Invalid)?;
                }
            }
            if !rest.is_empty() {
                return Err(Invalid);
            }
        }
        Ok(())
    }

    fn slot(&mut self, i: u32, kind: Kind, id: &Value, phase: Phase) -> Result<&mut Slot> {
        if phase == Phase::Start && self.slots.contains_key(&i) {
            return Err(Invalid);
        }
        let slot = self.slots.entry(i).or_insert(Slot {
            kind,
            id: None,
            end: None,
            call: None,
            done: false,
        });
        if slot.kind != kind || (slot.done && phase != Phase::Snapshot) {
            return Err(Invalid);
        }
        bind(&mut slot.id, id)?;
        if !id.is_null()
            && self
                .ids
                .insert(string(id)?.into(), i)
                .is_some_and(|n| n != i)
        {
            return Err(Invalid);
        }
        if phase == Phase::Done {
            slot.done = true;
        }
        Ok(slot)
    }
}

impl Decoder<'_> {
    async fn argument_receipt(&mut self, i: u32, args: &str) -> Result {
        if let Some(known) = self.fragments.get(&i) {
            if known != args {
                return Err(Invalid);
            }
        } else if !self.sealed.contains(&i) {
            self.arguments(i, args).await?;
        } else if !args.is_empty() {
            return Err(Invalid);
        }
        self.sealed.insert(i);
        Ok(())
    }

    async fn response_args(&mut self, v: &Value, done: bool) -> Result {
        let i = index(&v["output_index"])?;
        let slot = self
            .responses
            .slot(i, Kind::Call, &v["item_id"], Phase::Update)?;
        let (id, name) = slot.call.as_ref().ok_or(Invalid)?;
        if (!v["name"].is_null() && string(&v["name"])? != name)
            || (!v["call_id"].is_null() && string(&v["call_id"])? != id)
            || self.sealed.contains(&i)
        {
            return Err(Invalid);
        }
        if done {
            self.argument_receipt(i, string(&v["arguments"])?).await
        } else {
            self.arguments(i, string(&v["delta"])?).await
        }
    }

    async fn response_call(&mut self, i: u32, item: &Value, phase: Phase) -> Result {
        let identity = (
            string(&item["call_id"])?.to_owned(),
            string(&item["name"])?.to_owned(),
        );
        let slot = self.responses.slots.get_mut(&i).ok_or(Invalid)?;
        if let Some(known) = &slot.call {
            if *known != identity {
                return Err(Invalid);
            }
        } else {
            slot.call = Some(identity);
            self.tool(i, &item["call_id"], &item["name"]).await?;
        }
        if phase == Phase::Start {
            if !item["arguments"].is_null() {
                self.arguments(i, string(&item["arguments"])?).await?;
            }
            Ok(())
        } else {
            self.argument_receipt(i, string(&item["arguments"])?).await
        }
    }

    async fn response_text(
        &mut self,
        i: Option<u32>,
        channel: Channel,
        part: u32,
        body: &str,
        complete: bool,
    ) -> Result {
        let key = (i, channel, part);
        let current = self.responses.text.entry(key).or_default();
        if complete {
            if !current.body.is_empty() || current.closed {
                current.closed = true;
                return if current.body == body {
                    Ok(())
                } else {
                    Err(Invalid)
                };
            }
            current.closed = true;
        } else if current.closed {
            return Err(Invalid);
        }
        if body.is_empty() {
            return Ok(());
        }
        current.body.push_str(body);
        self.responses.emitted[usize::from(channel != Channel::Text)].push_str(body);
        self.out
            .emit(if channel == Channel::Text {
                Part::Text(body.into())
            } else {
                Part::Reasoning(body.into())
            })
            .await
    }

    async fn text_event(&mut self, v: &Value, channel: Channel, done: bool) -> Result {
        let i = v.get("output_index").map(index).transpose()?;
        if let Some(i) = i {
            self.responses
                .slot(i, channel.kind(), &v["item_id"], Phase::Update)?;
        } else if !v["item_id"].is_null() {
            return Err(Invalid);
        }
        let key = if channel == Channel::Summary {
            "summary_index"
        } else {
            "content_index"
        };
        let part = v.get(key).map(index).transpose()?.unwrap_or(0);
        let layout = match (self.responses.layouts.get(&channel), i) {
            (None | Some(Layout::Compact), None) if part == 0 => Layout::Compact,
            (None | Some(Layout::Indexed), Some(_)) => Layout::Indexed,
            _ => return Err(Invalid),
        };
        self.responses.layouts.insert(channel, layout);
        let text = if let Some(block) = v.get("part").filter(|part| !part.is_null()) {
            if !done && self.responses.text.contains_key(&(i, channel, part)) {
                return Err(Invalid);
            }
            channel.read(block)?
        } else {
            string(&v[if done { "text" } else { "delta" }])?
        };
        self.response_text(i, channel, part, text, done).await
    }

    async fn text_snapshot(
        &mut self,
        i: u32,
        item: &Value,
        channel: Channel,
        phase: Phase,
    ) -> Result {
        let blocks = match &item[channel.field()] {
            Value::Null if channel.kind() == Kind::Reasoning || phase == Phase::Start => &[][..],
            value => list(value)?,
        };
        if !blocks.is_empty() {
            let layout = self
                .responses
                .layouts
                .entry(channel)
                .or_insert(Layout::Indexed);
            match *layout {
                Layout::Compact if blocks.len() == 1 && phase != Phase::Start => {
                    let prior = self
                        .responses
                        .text
                        .remove(&(None, channel, 0))
                        .ok_or(Invalid)?;
                    self.responses.text.insert((Some(i), channel, 0), prior);
                    *layout = Layout::Bound(i);
                }
                Layout::Bound(old) if old == i && blocks.len() == 1 => {}
                Layout::Indexed => {}
                _ => return Err(Invalid),
            }
        }
        if phase != Phase::Start
            && self
                .responses
                .text
                .range((Some(i), channel, blocks.len() as u32)..=(Some(i), channel, u32::MAX))
                .next()
                .is_some()
        {
            return Err(Invalid);
        }
        for (n, block) in blocks.iter().enumerate() {
            self.response_text(
                Some(i),
                channel,
                n as u32,
                channel.read(block)?,
                phase != Phase::Start,
            )
            .await?;
        }
        Ok(())
    }

    async fn response_item(&mut self, i: u32, item: &Value, id: &Value, phase: Phase) -> Result {
        let kind = Kind::parse(item)?;
        shape(
            item,
            match kind {
                Kind::Call => &["arguments"],
                Kind::Message => &["content"],
                Kind::Reasoning => &["content", "summary"],
            },
        )?;
        if kind == Kind::Message && !item["role"].is_null() && item["role"] != "assistant" {
            return Err(Invalid);
        }
        let terminal = match item["status"].as_str() {
            None if item["status"].is_null() => None,
            Some("in_progress") if phase == Phase::Start => None,
            Some("completed") if phase != Phase::Start => Some(ItemEnd::Completed),
            Some("incomplete") if phase != Phase::Start => Some(ItemEnd::Incomplete),
            _ => return Err(Invalid),
        };
        if phase == Phase::Snapshot
            && self.responses.slots.get(&i).is_some_and(|s| s.done)
            && kind != Kind::Call
        {
            for channel in [Channel::Text, Channel::Summary, Channel::Reasoning] {
                if channel.kind() != kind {
                    continue;
                }
                let n = item[channel.field()].as_array().map_or(0, Vec::len);
                if n != 0
                    && !self
                        .responses
                        .text
                        .contains_key(&(Some(i), channel, (n - 1) as u32))
                {
                    return Err(Invalid);
                }
            }
        }
        let slot = self.responses.slot(i, kind, id, phase)?;
        if let Some(end) = terminal
            && slot.end.replace(end).is_some_and(|old| old != end)
        {
            return Err(Invalid);
        }
        match kind {
            Kind::Call => self.response_call(i, item, phase).await,
            Kind::Message => self.text_snapshot(i, item, Channel::Text, phase).await,
            Kind::Reasoning => {
                self.text_snapshot(i, item, Channel::Summary, phase).await?;
                self.text_snapshot(i, item, Channel::Reasoning, phase).await
            }
        }
    }

    pub(super) async fn response_snapshot(&mut self, v: &Value, expected: Option<&str>) -> Result {
        let status = string(&v["status"])?;
        bind(&mut self.responses.response_id, &v["id"])?;
        shape(v, &["output", "incomplete_details"])?;
        if expected.is_some_and(|s| s != status) {
            return Err(Invalid);
        }
        let truncated = match status {
            "completed" if v["incomplete_details"].is_null() => false,
            "incomplete" if v["incomplete_details"]["reason"] == "max_output_tokens" => true,
            _ => return Err(Invalid),
        };
        if let Some(output) = v.get("output") {
            let items = list(output)?;
            if self
                .responses
                .slots
                .keys()
                .next_back()
                .is_some_and(|i| *i as usize >= items.len())
            {
                return Err(Invalid);
            }
            let had_tools = !self.tools.is_empty();
            for (n, item) in items.iter().enumerate() {
                let i = n as u32;
                if had_tools && item["type"] == "function_call" && !self.tools.contains(&i) {
                    return Err(Invalid);
                }
                if !truncated && !item["status"].is_null() && item["status"] != "completed" {
                    return Err(Invalid);
                }
                self.response_item(i, item, &item["id"], Phase::Snapshot)
                    .await?;
            }
            if self
                .responses
                .text
                .keys()
                .any(|(slot, _, _)| slot.is_none())
            {
                return Err(Invalid);
            }
        } else if expected.is_none() {
            return Err(Invalid);
        }
        if !truncated
            && self
                .responses
                .slots
                .values()
                .any(|slot| slot.end == Some(ItemEnd::Incomplete))
        {
            return Err(Invalid);
        }
        self.responses.verify_order()?;
        self.stop = Some(if truncated {
            Stop::Length
        } else if self.tools.is_empty() {
            Stop::Complete
        } else {
            Stop::ToolUse
        });
        self.usage(&v["usage"]).await
    }

    pub(super) async fn response_event(&mut self, v: &Value) -> Result<bool> {
        bind(&mut self.responses.response_id, &v["response_id"])?;
        let event = string(&v["type"])?;
        // The response and item have statuses. The event only names a transition.
        if !v["status"].is_null() {
            return Err(Invalid);
        }
        shape(
            v,
            match event {
                "response.created"
                | "response.in_progress"
                | "response.queued"
                | "response.completed"
                | "response.incomplete" => &["response"],
                "response.output_item.added" | "response.output_item.done" => &["item"],
                "response.content_part.added"
                | "response.content_part.done"
                | "response.reasoning_summary_part.added"
                | "response.reasoning_summary_part.done" => &["part"],
                "response.function_call_arguments.done" => &["arguments"],
                _ => &[],
            },
        )?;
        match event {
            "response.created" | "response.in_progress" | "response.queued" => {
                shape(&v["response"], &["output"])?;
                if v["response"]
                    .get("output")
                    .is_some_and(|out| !out.as_array().is_some_and(Vec::is_empty))
                    || (!v["response"]["status"].is_null()
                        && !matches!(
                            v["response"]["status"].as_str(),
                            Some("queued" | "in_progress")
                        ))
                {
                    return Err(Invalid);
                }
                bind(&mut self.responses.response_id, &v["response"]["id"])?;
            }
            "response.output_item.added" | "response.output_item.done" => {
                let phase = if event.ends_with(".done") {
                    Phase::Done
                } else {
                    Phase::Start
                };
                let i = index(&v["output_index"])?;
                let item = &v["item"];
                let id = if v["item_id"].is_null() {
                    &item["id"]
                } else {
                    if !item["id"].is_null() && item["id"] != v["item_id"] {
                        return Err(Invalid);
                    }
                    &v["item_id"]
                };
                self.response_item(i, item, id, phase).await?;
            }
            "response.function_call_arguments.delta" | "response.function_call_arguments.done" => {
                self.response_args(v, event.ends_with(".done")).await?;
            }
            "response.content_part.added"
            | "response.content_part.done"
            | "response.reasoning_summary_part.added"
            | "response.reasoning_summary_part.done" => {
                let channel = match string(&v["part"]["type"])? {
                    "output_text" => Channel::Text,
                    "summary_text" => Channel::Summary,
                    "reasoning_text" => Channel::Reasoning,
                    _ => return Err(Invalid),
                };
                if event.starts_with("response.reasoning_summary_part.")
                    != (channel == Channel::Summary)
                {
                    return Err(Invalid);
                }
                self.text_event(v, channel, event.ends_with(".done"))
                    .await?;
            }
            "response.output_text.delta" | "response.output_text.done" => {
                self.text_event(v, Channel::Text, event.ends_with(".done"))
                    .await?
            }
            "response.reasoning_summary_text.delta" | "response.reasoning_summary_text.done" => {
                self.text_event(v, Channel::Summary, event.ends_with(".done"))
                    .await?
            }
            "response.reasoning_text.delta" | "response.reasoning_text.done" => {
                self.text_event(v, Channel::Reasoning, event.ends_with(".done"))
                    .await?
            }
            "response.completed" | "response.incomplete" => {
                let status = if event == "response.completed" {
                    "completed"
                } else {
                    "incomplete"
                };
                self.response_snapshot(&v["response"], Some(status)).await?;
                self.end().await?;
                return Ok(true);
            }
            "response.output_text.annotation.added" | "ping" => {}
            // A new output/refusal kind cannot be assumed to be metadata.
            _ => return Err(Invalid),
        }
        Ok(false)
    }
}
