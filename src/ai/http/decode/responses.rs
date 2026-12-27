//! Reconcile the redundant tool and text receipts of a single Responses call.
mod events;
mod metadata;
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

    fn validate(self, item: &Value) -> Result {
        shape(
            item,
            match self {
                Self::Call => &["arguments"],
                Self::Message => &["content"],
                Self::Reasoning => &["content", "summary"],
            },
        )?;
        if self == Self::Message && !item["role"].is_null() && item["role"] != "assistant" {
            return Err(Invalid);
        }
        Ok(())
    }

    fn channels(self) -> impl Iterator<Item = Channel> {
        [Channel::Text, Channel::Summary, Channel::Reasoning]
            .into_iter()
            .filter(move |channel| channel.kind() == self)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum ItemEnd {
    Completed,
    Incomplete,
}

impl ItemEnd {
    fn read(status: &Value, phase: Phase) -> Result<Option<Self>> {
        if status.is_null() {
            return Ok(None);
        }
        match (phase, string(status)?) {
            (Phase::Start, "in_progress") => Ok(None),
            (Phase::Done | Phase::Snapshot, "completed") => Ok(Some(Self::Completed)),
            (Phase::Done | Phase::Snapshot, "incomplete") => Ok(Some(Self::Incomplete)),
            _ => Err(Invalid),
        }
    }
}

struct CallIdentity {
    id: String,
    name: String,
}

impl CallIdentity {
    // An item reports both fields. An arguments event can echo either.
    fn check(&self, id: Option<&str>, name: Option<&str>) -> Result {
        if id.is_some_and(|id| id != self.id) || name.is_some_and(|name| name != self.name) {
            return Err(Invalid);
        }
        Ok(())
    }
}

struct Slot {
    end: Option<ItemEnd>,
    kind: Kind,
    id: Option<String>,
    call: Option<CallIdentity>,
    done: bool,
}

impl Slot {
    fn bind_id(&mut self, i: u32, id: &Value, ids: &mut BTreeMap<String, u32>) -> Result {
        bind(&mut self.id, id)?;
        if !id.is_null() && ids.insert(string(id)?.into(), i).is_some_and(|n| n != i) {
            return Err(Invalid);
        }
        Ok(())
    }

    fn register_call(&mut self, item: &Value) -> Result<bool> {
        let id = string(&item["call_id"])?;
        let name = string(&item["name"])?;
        if let Some(known) = &self.call {
            known.check(Some(id), Some(name))?;
            return Ok(false);
        }
        self.call = Some(CallIdentity {
            id: id.into(),
            name: name.into(),
        });
        Ok(true)
    }

    fn check_arguments(&self, event: &Value) -> Result {
        let call = self.call.as_ref().ok_or(Invalid)?;
        let echo = |field: &str| {
            event
                .get(field)
                .filter(|v| !v.is_null())
                .map(string)
                .transpose()
        };
        let name = echo("name")?;
        call.check(echo("call_id")?, name)
    }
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

    fn part_index(self, v: &Value) -> Result<u32> {
        let key = if self == Self::Summary {
            "summary_index"
        } else {
            "content_index"
        };
        Ok(v.get(key).map(index).transpose()?.unwrap_or(0))
    }

    fn blocks(self, item: &Value, phase: Phase) -> Result<&[Value]> {
        match &item[self.field()] {
            Value::Null if self.kind() == Kind::Reasoning || phase == Phase::Start => Ok(&[]),
            value => list(value),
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

impl Layout {
    // Empty items compete for ownership too. Only done/snapshot may bind
    // an unindexed delta to the single matching slot.
    fn verify(self, mut candidates: impl Iterator<Item = u32>) -> Result {
        match self {
            Self::Indexed => Ok(()),
            Self::Compact if candidates.next().is_none() => Ok(()),
            Self::Bound(i) if candidates.next() == Some(i) && candidates.next().is_none() => Ok(()),
            _ => Err(Invalid),
        }
    }
}

impl State {
    fn verify_order(&self) -> Result {
        for (channel, layout) in &self.layouts {
            let candidates = self
                .slots
                .iter()
                .filter(|(_, s)| s.kind == channel.kind())
                .map(|(i, _)| *i);
            layout.verify(candidates)?;
        }
        self.verify_rendering(Kind::Message, &self.emitted[0])?;
        self.verify_rendering(Kind::Reasoning, &self.emitted[1])
    }

    // With no indexed items there is no canonical order to compare to.
    // Keep summary and reasoning deltas in their arrival order.
    fn verify_rendering(&self, kind: Kind, mut rest: &str) -> Result {
        if !self.slots.values().any(|s| s.kind == kind) {
            return Ok(());
        }
        for ((_, channel, _), text) in &self.text {
            if channel.kind() == kind {
                rest = rest.strip_prefix(&text.body).ok_or(Invalid)?;
            }
        }
        if !rest.is_empty() {
            return Err(Invalid);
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
        slot.bind_id(i, id, &mut self.ids)?;
        if phase == Phase::Done {
            slot.done = true;
        }
        Ok(slot)
    }

    // Check all channels before accepting any block of a closed item.
    fn check_closed_blocks(&self, i: u32, kind: Kind, item: &Value) -> Result {
        for channel in kind.channels() {
            let n = item[channel.field()].as_array().map_or(0, Vec::len);
            if n != 0 && !self.text.contains_key(&(Some(i), channel, (n - 1) as u32)) {
                return Err(Invalid);
            }
        }
        Ok(())
    }

    fn accept_item(&mut self, i: u32, item: &Value, id: &Value, phase: Phase) -> Result<&mut Slot> {
        let kind = Kind::parse(item)?;
        kind.validate(item)?;
        let terminal = ItemEnd::read(&item["status"], phase)?;
        if phase == Phase::Snapshot && self.slots.get(&i).is_some_and(|s| s.done) {
            self.check_closed_blocks(i, kind, item)?;
        }
        let slot = self.slot(i, kind, id, phase)?;
        if let Some(end) = terminal
            && slot.end.replace(end).is_some_and(|old| old != end)
        {
            return Err(Invalid);
        }
        Ok(slot)
    }

    fn text_position(&mut self, v: &Value, channel: Channel) -> Result<(Option<u32>, u32)> {
        let i = v.get("output_index").map(index).transpose()?;
        if let Some(i) = i {
            self.slot(i, channel.kind(), &v["item_id"], Phase::Update)?;
        } else if !v["item_id"].is_null() {
            return Err(Invalid);
        }
        let part = channel.part_index(v)?;
        let layout = match (self.layouts.get(&channel), i) {
            (None | Some(Layout::Compact), None) if part == 0 => Layout::Compact,
            (None | Some(Layout::Indexed), Some(_)) => Layout::Indexed,
            _ => return Err(Invalid),
        };
        self.layouts.insert(channel, layout);
        Ok((i, part))
    }

    fn bind_blocks(&mut self, i: u32, channel: Channel, count: usize, phase: Phase) -> Result {
        let layout = self.layouts.entry(channel).or_insert(Layout::Indexed);
        match *layout {
            Layout::Compact if count == 1 && phase != Phase::Start => {
                let prior = self.text.remove(&(None, channel, 0)).ok_or(Invalid)?;
                self.text.insert((Some(i), channel, 0), prior);
                *layout = Layout::Bound(i);
            }
            Layout::Bound(old) if old == i && count == 1 => {}
            Layout::Indexed => {}
            _ => return Err(Invalid),
        }
        Ok(())
    }

    fn snapshot_status(&mut self, v: &Value, expected: Option<&str>) -> Result<bool> {
        let status = string(&v["status"])?;
        bind(&mut self.response_id, &v["id"])?;
        shape(v, &["output", "incomplete_details"])?;
        if expected.is_some_and(|s| s != status) {
            return Err(Invalid);
        }
        match status {
            "completed" if v["incomplete_details"].is_null() => Ok(false),
            "incomplete" if v["incomplete_details"]["reason"] == "max_output_tokens" => Ok(true),
            _ => Err(Invalid),
        }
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
        slot.check_arguments(v)?;
        if self.sealed.contains(&i) {
            return Err(Invalid);
        }
        if done {
            self.argument_receipt(i, string(&v["arguments"])?).await
        } else {
            self.arguments(i, string(&v["delta"])?).await
        }
    }

    async fn response_call(
        &mut self,
        i: u32,
        item: &Value,
        phase: Phase,
        new_call: bool,
    ) -> Result {
        if new_call {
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
        let (i, part) = self.responses.text_position(v, channel)?;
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
        let blocks = channel.blocks(item, phase)?;
        if !blocks.is_empty() {
            self.responses
                .bind_blocks(i, channel, blocks.len(), phase)?;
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
        let slot = self.responses.accept_item(i, item, id, phase)?;
        let kind = slot.kind;
        if kind == Kind::Call {
            let new_call = slot.register_call(item)?;
            return self.response_call(i, item, phase, new_call).await;
        }
        for channel in kind.channels() {
            self.text_snapshot(i, item, channel, phase).await?;
        }
        Ok(())
    }

    fn check_snapshot_item(
        &self,
        i: u32,
        item: &Value,
        had_tools: bool,
        truncated: bool,
    ) -> Result {
        if had_tools && item["type"] == "function_call" && !self.tools.contains(&i) {
            return Err(Invalid);
        }
        if !truncated && !item["status"].is_null() && item["status"] != "completed" {
            return Err(Invalid);
        }
        Ok(())
    }

    async fn response_output(&mut self, items: &[Value], truncated: bool) -> Result {
        if self
            .responses
            .slots
            .keys()
            .next_back()
            .is_some_and(|i| *i as usize >= items.len())
        {
            return Err(Invalid);
        }

        // Capture this before the loop. A snapshot may introduce a whole
        // batch, but may not extend a previously announced one.
        let had_tools = !self.tools.is_empty();
        for (n, item) in items.iter().enumerate() {
            let i = n as u32;
            self.check_snapshot_item(i, item, had_tools, truncated)?;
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
        Ok(())
    }

    fn response_stop(&self, truncated: bool) -> Result<Stop> {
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

        Ok(if truncated {
            Stop::Length
        } else if self.tools.is_empty() {
            Stop::Complete
        } else {
            Stop::ToolUse
        })
    }

    pub(super) async fn response_snapshot(&mut self, v: &Value, expected: Option<&str>) -> Result {
        let truncated = self.responses.snapshot_status(v, expected)?;
        match v.get("output") {
            Some(output) => self.response_output(list(output)?, truncated).await?,
            None if expected.is_none() => return Err(Invalid),
            None => {}
        }
        self.stop = Some(self.response_stop(truncated)?);
        self.usage(&v["usage"]).await
    }
}
