use loushang::ai::*;
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tokio::sync::mpsc;

fn model(price: Value) -> Model {
    let mut data: Value = serde_json::from_str(include_str!("../data/lab.json")).unwrap();
    data["bindings"][0]["pricing"] = price;
    Catalog::from_json(&data.to_string())
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}

fn usd() -> Value {
    json!({"currency":"USD","input":1,"output":2,"cacheRead":0.25})
}

fn counts() -> Usage {
    Usage {
        input: Some(60),
        output: Some(15),
        reasoning: Some(3),
        cache_read: Some(40),
        cache_write: Some(0),
        total: Some(115),
    }
}

struct Feed {
    busy: AtomicBool,
    hold: bool,
}

#[async_trait::async_trait]
impl Adapter for Feed {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(json!({"secret":"PRIVATE-PREPARED"}))
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        if self.busy.swap(false, Ordering::SeqCst) {
            out.report_transport(Transport::HttpStatus(503));
            return Err(CallError::Unavailable);
        }
        out.report_transport(Transport::HttpStatus(200));
        out.emit(Part::Reasoning("PRIVATE-NOTE".into())).await?;
        out.emit(Part::Text("PRIVATE-REPLY".into())).await?;
        out.emit(Part::Usage(Usage {
            input: Some(100),
            output: Some(10),
            cache_write: Some(0),
            ..Usage::default()
        }))
        .await?;
        // Later updates omit the previously reported write count.
        out.emit(Part::Usage(Usage {
            cache_write: None,
            ..counts()
        }))
        .await?;
        if self.hold {
            std::future::pending::<()>().await;
        }
        out.emit(Part::End(Stop::Complete)).await
    }
}

struct Receipt {
    id: String,
    attempts: u16,
    observed: Vec<Transport>,
    usage: Usage,
    result: Result<Stop, CallError>,
}
struct Audit(mpsc::Sender<Receipt>);
#[async_trait::async_trait]
impl Recorder for Audit {
    async fn record(&self, p: Prepared<'_>) -> Result<(), CallError> {
        assert!(!p.call_id.is_empty());
        Ok(())
    }

    fn finished_with_transport(&self, o: Outcome<'_>, observed: &[Transport]) {
        self.0
            .try_send(Receipt {
                id: o.call_id.into(),
                attempts: o.attempts,
                observed: observed.to_vec(),
                usage: o.usage.clone(),
                result: o.result,
            })
            .unwrap()
    }
}

#[tokio::test]
async fn one_call_one_final_usage_even_when_busy_or_cancelled() {
    for hold in [false, true] {
        tokio::time::timeout(std::time::Duration::from_secs(3), check_usage(hold))
            .await
            .unwrap();
    }
}

async fn check_usage(hold: bool) {
    let (tx, mut ends) = mpsc::channel(2);
    let (trace, mut events) = mpsc::channel(9);
    let mut opts = CallOptions::with_adapter(Feed {
        busy: true.into(),
        hold,
    });
    opts.max_attempts = 2;
    opts.trace = Some(trace);
    opts.recorder = Some(Arc::new(Audit(tx)));
    let signal = opts.cancellation.clone();
    let mut flow = stream(&model(usd()), Context::user("PRIVATE-PROMPT"), opts)
        .await
        .unwrap();
    let watch = flow.monitor();
    let id = watch.snapshot().call_id;
    let mut updates = Vec::new();
    while let Some(e) = flow.next().await {
        if let Event::Usage(u) = e {
            updates.push(u);
            if hold && updates.len() == 2 {
                signal.cancel();
            }
        }
    }
    assert_eq!(
        updates,
        [
            Usage {
                input: Some(100),
                output: Some(10),
                cache_write: Some(0),
                ..Usage::default()
            },
            counts()
        ]
    );
    let result = flow.finish().await;
    let expected = if hold {
        Err(CallError::Cancelled)
    } else {
        Ok(Stop::Complete)
    };
    assert_eq!(
        result.as_ref().map(|r| r.stop).map_err(Clone::clone),
        expected
    );
    if let Ok(r) = result {
        assert_eq!(r.usage, counts());
        assert_price(r.cost.unwrap(), "USD", 0.0001);
    }
    let end = ends.try_recv().unwrap();
    assert!(ends.try_recv().is_err());
    assert_eq!(end.id, id);
    assert_eq!(end.attempts, 2);
    assert_eq!(
        end.observed,
        [Transport::HttpStatus(503), Transport::HttpStatus(200)]
    );
    assert_eq!(end.usage, counts());
    assert_eq!(end.result, expected);
    let snapshot = watch.snapshot();
    assert_eq!(snapshot.call_id, id);
    assert_eq!(snapshot.attempt, 2);
    assert_eq!(snapshot.usage, counts());
    assert_eq!(snapshot.dropped_traces, 0);
    assert_eq!(snapshot.stage, Stage::Finished(expected.clone()));
    assert!(!format!("{snapshot:?}").contains("PRIVATE-"));
    check_trace(&mut events, &id, expected);
}

fn check_trace(events: &mut mpsc::Receiver<Trace>, id: &str, result: Result<Stop, CallError>) {
    use Stage::*;
    for (attempt, stage) in [
        (1, Preparing),
        (1, Sending),
        (1, Retry),
        (2, Preparing),
        (2, Sending),
        (2, Finished(result)),
    ] {
        let event = events.try_recv().unwrap();
        assert!(!format!("{event:?}").contains("PRIVATE-"));
        assert_eq!(
            event,
            Trace {
                call_id: id.into(),
                attempt,
                stage
            }
        );
    }
    assert!(events.try_recv().is_err());
}

fn assert_price(price: Cost, unit: &str, total: f64) {
    assert_eq!(price.currency, unit);
    for (actual, fraction) in [
        (price.input, 0.6),
        (price.output, 0.3),
        (price.cache_read, 0.1),
        (price.cache_write, 0.),
        (price.total, 1.),
    ] {
        assert!((actual - total * fraction).abs() < 1e-14);
    }
}

async fn quote(m: &Model) -> Reply {
    let opts = CallOptions::with_adapter(Feed {
        busy: false.into(),
        hold: false,
    });
    complete(m, Context::user("问"), opts).await.unwrap()
}

#[tokio::test]
async fn same_name_different_prices_never_reprice_previous_replies() {
    let original = model(usd());
    let old = quote(&original).await;
    let revised = model(json!({"currency":"CNY","input":2,"output":4,"cacheRead":0.5}));
    assert_eq!(original.id(), revised.id());
    assert_price(quote(&revised).await.cost.unwrap(), "CNY", 0.0002);
    assert_price(old.cost.unwrap(), "USD", 0.0001);
    let unknown = quote(&model(json!({"currency":"USD","input":1,"output":2}))).await;
    assert_eq!(unknown.usage, counts());
    assert_eq!(unknown.cost, None);
    let free = quote(&model(
        json!({"currency":"USD","input":0,"output":0,"cacheRead":0}),
    ))
    .await;
    assert_eq!(free.cost.unwrap().total, 0.);
}
