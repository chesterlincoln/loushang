use loushang::ai::*;
use serde_json::Value;
use std::sync::{Arc, Mutex};

struct Parts(Vec<Usage>, bool);
#[async_trait::async_trait]
impl Adapter for Parts {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text("ok".into())).await?;
        for u in &self.0 {
            out.emit(Part::Usage(u.clone())).await?;
        }
        if self.1 {
            return Err(CallError::OutcomeUnknown);
        }
        out.emit(Part::End(Stop::Complete)).await
    }
}
#[derive(Default)]
struct Audit(Mutex<Vec<Usage>>);
#[async_trait::async_trait]
impl Recorder for Audit {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        Ok(())
    }
    fn finished(&self, o: Outcome<'_>) {
        self.0.lock().unwrap().push(o.usage.clone());
    }
}
fn model() -> Model {
    Catalog::builtin()
        .unwrap()
        .resolve("deepseek/deepseek-v4-pro")
        .unwrap()
        .clone()
}
#[tokio::test]
async fn complementary_snapshots_reach_all_consumers() {
    let first = Usage {
        input: Some(60),
        cache_read: Some(40),
        cache_write: Some(0),
        ..Default::default()
    };
    let last = Usage {
        output: Some(15),
        reasoning: Some(3),
        total: Some(115),
        ..Default::default()
    };
    let merged = Usage {
        output: Some(15),
        reasoning: Some(3),
        total: Some(115),
        ..first.clone()
    };
    for lost in [false, true] {
        let audit = Arc::new(Audit::default());
        let mut opts = CallOptions::with_adapter(Parts(vec![first.clone(), last.clone()], lost));
        opts.recorder = Some(audit.clone());
        let mut r = stream(&model(), Context::user("test"), opts).await.unwrap();
        let view = r.monitor();
        assert_eq!(r.next().await, Some(Event::Text("ok".into())));
        assert_eq!(r.next().await, Some(Event::Usage(first.clone())));
        assert_eq!(r.next().await, Some(Event::Usage(merged.clone())));
        assert_eq!(r.next().await, None);
        let result = r.finish().await;
        assert_eq!(view.snapshot().usage, merged);
        assert_eq!(
            audit.0.lock().unwrap().as_slice(),
            std::slice::from_ref(&merged)
        );
        if lost {
            assert_eq!(result, Err(CallError::OutcomeUnknown));
        } else {
            let reply = result.unwrap();
            assert_eq!(reply.usage, merged);
            let estimate = reply.cost.unwrap();
            assert!(
                (estimate.total - (60. * 0.435 + 40. * 0.003625 + 15. * 0.87) / 1e6).abs() < 1e-14
            );
        }
    }
}
#[tokio::test]
async fn unsupported_or_inconsistent_breakdowns_are_not_prices() {
    let base = Usage {
        input: Some(30),
        output: Some(2),
        cache_read: Some(0),
        cache_write: Some(0),
        ..Default::default()
    };
    for u in [
        Usage {
            total: Some(99),
            ..base.clone()
        },
        Usage {
            reasoning: Some(3),
            ..base.clone()
        },
        Usage {
            input: Some(u64::MAX),
            ..base.clone()
        },
        Usage {
            cache_write: Some(2),
            ..base
        },
        Usage {
            total: Some(32),
            ..Default::default()
        },
    ] {
        let r = complete(
            &model(),
            Context::user("hi"),
            CallOptions::with_adapter(Parts(vec![u.clone()], false)),
        )
        .await
        .unwrap();
        assert_eq!(r.usage, u);
        assert!(r.cost.is_none());
        assert_eq!(r.text, "ok");
    }
}

#[tokio::test]
async fn cancellation_keeps_accepted_counters_without_granting_success() {
    let usage = Usage {
        input: Some(19),
        ..Default::default()
    };
    let audit = Arc::new(Audit::default());
    let mut opts = CallOptions::with_adapter(Parts(vec![usage.clone()], false));
    opts.recorder = Some(audit.clone());
    let cancel = opts.cancellation.clone();
    let mut events = stream(&model(), Context::user("hi"), opts).await.unwrap();
    let view = events.monitor();
    assert_eq!(events.next().await, Some(Event::Text("ok".into())));
    assert_eq!(events.next().await, Some(Event::Usage(usage.clone())));
    cancel.cancel();
    assert_eq!(events.finish().await, Err(CallError::Cancelled));
    assert_eq!(view.snapshot().usage, usage);
    assert_eq!(*audit.0.lock().unwrap(), [usage]);
}

#[tokio::test]
async fn a_positive_charge_that_rounds_to_zero_invalidates_the_estimate_only() {
    let mut data: Value = serde_json::from_str(include_str!("../data/lab.json")).unwrap();
    let normal =
        serde_json::json!({"currency":"USD","input":1,"output":2,"cacheRead":3,"cacheWrite":4});
    let measured = Usage {
        input: Some(1),
        output: Some(1),
        reasoning: Some(1),
        cache_read: Some(1),
        cache_write: Some(1),
        total: Some(4),
    };
    let mut mispriced = Vec::new();
    for key in ["input", "output", "cacheRead", "cacheWrite"] {
        let mut price = normal.clone();
        price[key] = serde_json::json!(1e-319);
        data["bindings"][0]["pricing"] = price;
        let catalog = Catalog::from_json(&data.to_string()).unwrap();
        let m = catalog.resolve("lab/writer").unwrap();
        let p = m.pricing().unwrap();
        assert!(
            [Some(p.input), Some(p.output), p.cache_read, p.cache_write]
                .into_iter()
                .all(|v| v.is_some_and(|n| n > 0.))
        );
        let opts = CallOptions::with_adapter(Parts(vec![measured.clone()], false));
        let r = complete(m, Context::user("问"), opts).await.unwrap();
        assert_eq!(r.text, "ok");
        assert_eq!(r.stop, Stop::Complete);
        assert_eq!(r.usage, measured);
        if r.cost.is_some() {
            mispriced.push(key)
        }
    }
    assert_eq!(mispriced, Vec::<&str>::new());
}
