//! Each event name selects one transition and its structural fields.
use super::*;

enum Transition {
    Progress,
    Item(Phase),
    Arguments(Change),
    Text(Channel, Change),
    Part(Family, Change),
    Terminal(&'static str),
    Ping,
    Annotation,
}

enum Family {
    Content,
    Summary,
}

#[derive(PartialEq)]
enum Change {
    Push,
    Done,
}

impl Transition {
    fn read(v: &Value) -> Result<Self> {
        let name = string(&v["type"])?;
        if !v["status"].is_null() {
            return Err(Invalid);
        }
        let step = Self::identify(name)?;
        shape(v, step.allowed())?;
        Ok(step)
    }

    fn identify(name: &str) -> Result<Self> {
        match name {
            "response.created" | "response.queued" | "response.in_progress" => Ok(Self::Progress),
            "response.completed" => Ok(Self::Terminal("completed")),
            "response.incomplete" => Ok(Self::Terminal("incomplete")),
            "ping" => Ok(Self::Ping),
            "response.output_text.annotation.added" => Ok(Self::Annotation),
            _ => Self::update(name),
        }
    }

    fn update(name: &str) -> Result<Self> {
        let (what, action) = name.rsplit_once('.').ok_or(Invalid)?;
        match what {
            "response.output_item" => match action {
                "added" => Ok(Self::Item(Phase::Start)),
                "done" => Ok(Self::Item(Phase::Done)),
                _ => Err(Invalid),
            },
            "response.content_part" => Self::part(Family::Content, action),
            "response.reasoning_summary_part" => Self::part(Family::Summary, action),
            _ => Self::fragment(what, action),
        }
    }

    fn part(family: Family, action: &str) -> Result<Self> {
        let change = match action {
            "added" => Change::Push,
            "done" => Change::Done,
            _ => return Err(Invalid),
        };
        Ok(Self::Part(family, change))
    }

    fn fragment(what: &str, action: &str) -> Result<Self> {
        let change = match action {
            "delta" => Change::Push,
            "done" => Change::Done,
            _ => return Err(Invalid),
        };
        match what {
            "response.output_text" => Ok(Self::Text(Channel::Text, change)),
            "response.reasoning_text" => Ok(Self::Text(Channel::Reasoning, change)),
            "response.reasoning_summary_text" => Ok(Self::Text(Channel::Summary, change)),
            "response.function_call_arguments" => Ok(Self::Arguments(change)),
            _ => Err(Invalid),
        }
    }

    fn allowed(&self) -> &'static [&'static str] {
        match self {
            Self::Progress | Self::Terminal(_) => &["response"],
            Self::Item(_) => &["item"],
            Self::Part(_, _) => &["part"],
            Self::Arguments(Change::Done) => &["arguments"],
            Self::Arguments(Change::Push) | Self::Text(_, _) | Self::Ping | Self::Annotation => &[],
        }
    }
}

impl Family {
    fn channel(self, part: &Value) -> Result<Channel> {
        match (self, string(&part["type"])?) {
            (Self::Content, "output_text") => Ok(Channel::Text),
            (Self::Content, "reasoning_text") => Ok(Channel::Reasoning),
            (Self::Summary, "summary_text") => Ok(Channel::Summary),
            _ => Err(Invalid),
        }
    }
}

fn item_id(v: &Value) -> Result<&Value> {
    let reported = &v["item_id"];
    let embedded = &v["item"]["id"];
    if reported.is_null() {
        return Ok(embedded);
    }
    if !embedded.is_null() && embedded != reported {
        return Err(Invalid);
    }
    Ok(reported)
}

impl Decoder<'_> {
    pub(in super::super) async fn response_event(&mut self, v: &Value) -> Result<bool> {
        bind(&mut self.responses.response_id, &v["response_id"])?;
        self.apply_event(Transition::read(v)?, v).await
    }

    async fn apply_event(&mut self, step: Transition, v: &Value) -> Result<bool> {
        use Transition::*;
        match step {
            Progress => self.responses.progress(v),
            Item(phase) => self.item_event(v, phase).await,
            Arguments(change) => self.response_args(v, change == Change::Done).await,
            Text(channel, change) => self.text_event(v, channel, change == Change::Done).await,
            Part(family, change) => self.part_event(v, family, change).await,
            Terminal(status) => return self.confirm_response(&v["response"], status).await,
            Ping => control::envelope(v, &["response_id"]),
            Annotation => self.responses.annotation(v),
        }
        .map(|()| false)
    }

    async fn item_event(&mut self, v: &Value, phase: Phase) -> Result {
        self.response_item(index(&v["output_index"])?, &v["item"], item_id(v)?, phase)
            .await
    }

    async fn part_event(&mut self, v: &Value, family: Family, change: Change) -> Result {
        self.text_event(v, family.channel(&v["part"])?, change == Change::Done)
            .await
    }

    async fn confirm_response(&mut self, body: &Value, status: &str) -> Result<bool> {
        self.response_snapshot(body, Some(status)).await?;
        self.end().await?;
        Ok(true)
    }
}
