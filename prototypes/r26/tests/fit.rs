use async_trait::async_trait;
use loushang::{
    ai::{self, CallError, Context, Message, Part, Request},
    harness::context::window::{Balance::*, CapacityError::*, Count::*, Window, estimate_text},
};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::SeqCst},
};

const NORMAL: Window = Window {
    percent: 80,
    ceiling: None,
};
fn model() -> ai::Model {
    ai::Catalog::from_json(include_str!("../route.json"))
        .unwrap()
        .resolve("lab/editor")
        .unwrap()
        .clone()
}
fn generation() -> ai::Generation {
    ai::Generation {
        max_output_tokens: Some(512),
        ..Default::default()
    }
}
fn request<'a>(
    model: &'a ai::Model,
    context: &'a Context,
    generation: &'a ai::Generation,
) -> Request<'a> {
    Request {
        model,
        context,
        generation,
        streaming: false,
        schema: None,
    }
}
fn tools() -> Vec<ai::Tool> {
    vec![ai::Tool {
        name: "lookup".into(),
        description: "核对已授权的发票号码".into(),
        parameters: json!({"type":"object"}),
    }]
}

#[test]
fn sources_and_two_constraints_survive_boundaries() {
    let (m, c, g) = (model(), Context::user("金额"), generation());
    let r = request(&m, &c, &g);
    let room = NORMAL.assess(&r, |_| Measured(3276)).unwrap();
    assert_eq!(room.window, 4096);
    assert_eq!(room.input, Measured(3276));
    assert_eq!(room.balance, Available(0));
    let small = Window {
        ceiling: Some(1024),
        ..NORMAL
    };
    let over = small.assess(&r, |_| Estimated(513)).unwrap();
    assert_eq!(over.input, Estimated(513));
    assert_eq!(over.balance, Short(1));
    assert_eq!(
        small.assess(&r, |_| Measured(u64::MAX)).unwrap().balance,
        Short(u64::MAX - 512)
    );
}

#[test]
fn never_infer_zero_or_assume_a_default_output_cap() {
    let (m, c, g) = (model(), Context::user("需求"), generation());
    let r = request(&m, &c, &g);
    for count in [Measured(0), Estimated(0), Unknown] {
        assert_eq!(NORMAL.assess(&r, |_| count), Err(UnknownInput));
    }
    assert_eq!(
        NORMAL.assess(&request(&m, &c, &Default::default()), estimate_text),
        Err(MissingOutputLimit)
    );
    let tiny = Window {
        ceiling: Some(511),
        ..NORMAL
    };
    assert_eq!(tiny.assess(&r, estimate_text), Err(OutputTooLarge));
}

fn estimate(context: &Context) -> u64 {
    let room = NORMAL
        .assess(&request(&model(), context, &generation()), estimate_text)
        .unwrap();
    let Estimated(n) = room.input else {
        panic!("expected estimate")
    };
    n
}

#[test]
fn system_schema_history_and_authorized_resource_all_increase_cost() {
    let mut c = Context::user("请核对");
    let bare = estimate(&c);
    c.system = Some("只允许查询，不许付款。".into());
    let system = estimate(&c);
    c.tools = tools();
    let tool = estimate(&c);
    c.messages.insert(0, Message::User("上一轮金额".into()));
    c.messages
        .insert(1, Message::AssistantText("九十八元".into()));
    let history = estimate(&c);
    c.messages.push(Message::UserContent(vec![ai::Content::Text(
        "发票：98".into(),
    )]));
    assert!(bare < system && system < tool && tool < history && history < estimate(&c));
}

struct Local(Arc<AtomicUsize>);

#[async_trait]
impl ai::Adapter for Local {
    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        Ok(json!({"items":request.context.messages.len()}))
    }
    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), CallError> {
        self.0.fetch_add(1, SeqCst);
        if body["items"] == 1 {
            out.emit(Part::ToolStart {
                index: 0,
                id: "receipt".into(),
                name: "lookup".into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index: 0,
                fragment: "{}".into(),
            })
            .await?;
            out.emit(Part::End(ai::Stop::ToolUse)).await
        } else {
            out.emit(Part::Text("已查".into())).await?;
            out.emit(Part::End(ai::Stop::Complete)).await
        }
    }
}

struct Review(Window);

#[async_trait]
impl ai::Recorder for Review {
    async fn record(&self, _: ai::Prepared<'_>) -> Result<(), CallError> {
        Err(CallError::Recording)
    }
    async fn record_attempt(
        &self,
        input: Request<'_>,
        _: ai::Prepared<'_>,
    ) -> Result<(), CallError> {
        let result = self
            .0
            .assess(&input, estimate_text)
            .map_err(|_| CallError::Recording)?;
        match result.balance {
            Available(_) => Ok(()),
            Short(_) => Err(CallError::Recording),
        }
    }
}

fn options(sends: &Arc<AtomicUsize>, ceiling: Option<u64>) -> ai::CallOptions {
    let mut settings = ai::CallOptions::with_adapter(Local(sends.clone()));
    settings.generation = generation();
    settings.recorder = Some(Arc::new(Review(Window { ceiling, ..NORMAL })));
    settings
}

#[tokio::test]
async fn same_tool_pair_fits_then_shrinks_without_a_second_send() {
    let sends = Arc::new(AtomicUsize::new(0));
    let model = model();
    let mut c = Context::user("核对金额");
    c.system = Some("不要改动".into());
    c.tools = tools();
    let first = ai::complete(&model, c.clone(), options(&sends, None))
        .await
        .unwrap();
    c.messages.push(Message::Assistant(Box::new(first)));
    assert_eq!(
        NORMAL.assess(&request(&model, &c, &generation()), |_| panic!("unpaired")),
        Err(Invalid)
    );
    c.messages.push(Message::Tool {
        id: "receipt".into(),
        content: "98".repeat(600),
        failed: false,
    });
    let cost = estimate(&c);
    let narrow = ai::complete(&model, c.clone(), options(&sends, Some(1100))).await;
    assert_eq!(narrow, Err(CallError::Recording));
    assert_eq!(sends.load(SeqCst), 1);
    assert_eq!(estimate(&c), cost);
    let answer = ai::complete(&model, c, options(&sends, None))
        .await
        .unwrap();
    assert_eq!(answer.text, "已查");
    assert_eq!(sends.load(SeqCst), 2);
}

#[test]
fn reserving_the_entire_window_leaves_zero_and_cannot_expand_the_route() {
    let (m, c, g) = (model(), Context::user("金额"), generation());
    let r = request(&m, &c, &g);
    let limit = |n| {
        Window {
            percent: 100,
            ceiling: Some(n),
        }
        .assess(&r, |_| Measured(1))
    };
    assert_eq!(limit(512).unwrap().balance, Short(1));
    assert_eq!(limit(9000).unwrap().balance, Available(3583));
    assert_eq!(limit(0), Err(Invalid));
}
