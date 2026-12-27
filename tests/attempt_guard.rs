#![forbid(unsafe_code)]
#[path = "../examples/attempt_guard/permit.rs"]
mod permit;
#[path = "../examples/attempt_guard/shutdown.rs"]
mod shutdown;
use loushang::ai::*;
use permit::{Controller, protect};
use serde_json::{Value, json};
use shutdown::{Unconfirmed, revoke};
use std::sync::{
    Arc, OnceLock, Weak,
    atomic::{AtomicUsize, Ordering::SeqCst},
};
use std::time::Duration;
use tokio::sync::Notify;
const ORIGINAL: &str = "合成输入，只许交付给本次已授权的回调";

const WAIT: Duration = Duration::from_secs(3);

async fn bounded<T>(future: impl Future<Output = T>) -> T {
    tokio::time::timeout(WAIT, future).await.unwrap()
}

async fn open(opts: CallOptions) -> ReplyStream {
    bounded(stream(&model(), Context::user(ORIGINAL), opts))
        .await
        .unwrap()
}

async fn rejected(opts: CallOptions) {
    assert_eq!(
        bounded(stream(&model(), Context::user(ORIGINAL), opts))
            .await
            .err(),
        Some(CallError::Cancelled)
    );
}

fn model() -> Model {
    Catalog::from_json(include_str!("../data/lab.json"))
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}

#[derive(PartialEq, Eq)]
enum Cut {
    Prepare,
    PreparePanic,
    Idle,
    RecordError,
    RecordTimeout,
    RecordPanic,
    Record,
    Retry,
    Allowed,
    Lost,
    DelayedLoss,
    Pending,
}

struct Provider {
    cut: Cut,
    auth: OnceLock<Weak<Controller>>,
    seen: [AtomicUsize; 4],
    at_close: AtomicUsize,
    started: Notify,
    release: Notify,
}

impl Provider {
    // 按准备、记录、发送、结束通知的顺序记录实际进入次数。
    fn hits(&self) -> [usize; 4] {
        self.seen.each_ref().map(|c| c.load(SeqCst))
    }

    fn stop(&self) {
        let gate = self.auth.get().unwrap().upgrade().unwrap();
        self.at_close.store(gate.close(), SeqCst);
    }

    // 仅测试宿主保留探针，以读取实际进入次数并在回调内触发关闭。
    fn options(cut: Cut) -> (CallOptions, Arc<Controller>, Arc<Self>) {
        let provider = Arc::new(Self {
            cut,
            auth: OnceLock::new(),
            seen: Default::default(),
            at_close: AtomicUsize::new(0),
            started: Notify::new(),
            release: Notify::new(),
        });
        let (options, guard) = protect(CallOptions {
            adapter: Some(provider.clone()),
            recorder: Some(provider.clone()),
            max_attempts: 2,
            ..Default::default()
        })
        .unwrap();
        let control = Arc::new(guard);
        provider.auth.set(Arc::downgrade(&control)).unwrap();
        (options, control, provider)
    }
}

#[async_trait::async_trait]
impl Adapter for Provider {
    fn supports_assistant_text(&self) -> bool {
        true
    }
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        self.seen[0].fetch_add(1, SeqCst);
        assert!(matches!(&r.context.messages[..], [Message::User(x)] if x == ORIGINAL));
        assert!(self.cut != Cut::PreparePanic, "injected prepare unwind");
        if self.cut == Cut::Prepare {
            self.stop();
        }
        Ok(json!(ORIGINAL))
    }

    async fn send(&self, value: &Value, out: &Output) -> Result<(), CallError> {
        let first = self.seen[2].fetch_add(1, SeqCst) == 0;
        assert_eq!(value, ORIGINAL);
        match self.cut {
            Cut::Retry if first => {
                self.stop();
                return Err(CallError::Unavailable);
            }
            Cut::Allowed if first => return Err(CallError::Unavailable),
            Cut::Lost => return Err(CallError::OutcomeUnknown),
            Cut::DelayedLoss => {
                self.started.notify_one();
                self.release.notified().await;
                return Err(CallError::OutcomeUnknown);
            }
            Cut::Pending | Cut::Idle => {
                self.started.notify_one();
                return std::future::pending().await;
            }
            _ => {}
        }
        out.emit(Part::Text("已核对".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[async_trait::async_trait]
impl Recorder for Provider {
    async fn record(&self, p: Prepared<'_>) -> Result<(), CallError> {
        self.seen[1].fetch_add(1, SeqCst);
        assert_eq!(p.body, ORIGINAL);
        assert!(self.cut == Cut::RecordError, "missing logical request");
        Err(CallError::Unavailable)
    }

    async fn record_attempt(&self, r: Request<'_>, p: Prepared<'_>) -> Result<(), CallError> {
        let n = self.seen[1].fetch_add(1, SeqCst) + 1;
        assert_eq!(
            p.attempt as usize,
            if self.cut == Cut::Pending { 1 } else { n }
        );
        assert_eq!(p.body, ORIGINAL);
        assert!(matches!(&r.context.messages[..], [Message::User(x)] if x == ORIGINAL));
        match self.cut {
            Cut::Record => {
                self.stop();
                Ok(())
            }
            Cut::RecordTimeout => std::future::pending().await,
            Cut::RecordError => Err(CallError::Unavailable),
            Cut::RecordPanic => panic!("injected journal unwind"),
            _ => Ok(()),
        }
    }

    fn finished(&self, _: Outcome<'_>) {
        self.seen[3].fetch_add(1, SeqCst);
    }
}

#[tokio::test]
async fn no_second_borrow_after_close() {
    let (options, control, p) = Provider::options(Cut::Retry);
    let result = bounded(complete(&model(), Context::user(ORIGINAL), options)).await;
    assert_eq!(p.hits(), [1, 1, 1, 1]);
    assert_eq!(result.err(), Some(CallError::Cancelled));
    assert_eq!(p.at_close.load(SeqCst), 1);
    assert_eq!(control.close(), 0);
}

#[tokio::test]
async fn early_and_between_callbacks() {
    for (cut, hits, expected) in [
        (Cut::Prepare, [1, 0, 0, 1], CallError::Recording),
        (Cut::Record, [1, 1, 0, 1], CallError::Cancelled),
    ] {
        let (options, control, p) = Provider::options(cut);
        let result = bounded(complete(&model(), Context::user(ORIGINAL), options)).await;
        assert_eq!(result.err(), Some(expected));
        assert_eq!(p.hits(), hits);
        assert_eq!(p.at_close.load(SeqCst), 1);
        assert_eq!(control.close(), 0);
    }
}

#[tokio::test]
async fn fresh_grant_does_not_restore_old_clones() {
    let (options, control, p) = Provider::options(Cut::Allowed);
    let stale = options.clone();
    let adapter = stale.adapter.as_ref().unwrap();
    assert!(adapter.supports_assistant_text());
    drop(control);
    assert!(adapter.supports_assistant_text());
    let (current, grant, new) = Provider::options(Cut::Allowed);
    for opts in [options, stale] {
        assert_eq!(
            bounded(complete(&model(), Context::user(ORIGINAL), opts))
                .await
                .err(),
            Some(CallError::Cancelled)
        );
    }
    assert_eq!(p.hits(), [0; 4]);
    let reply = bounded(complete(&model(), Context::user(ORIGINAL), current))
        .await
        .unwrap();
    assert_eq!(reply.text, "已核对");
    assert_eq!(reply.stop, Stop::Complete);
    assert_eq!(new.hits(), [2, 2, 2, 1]);
    assert_eq!(grant.close(), 0);
    assert!(matches!(
        protect(CallOptions::default()),
        Err(CallError::InvalidInput)
    ));
}

#[tokio::test]
async fn ambiguous_delivery_remains_unknown() {
    let (opts, control, p) = Provider::options(Cut::Lost);
    let stream = open(opts).await;
    assert_eq!(
        bounded(stream.finish()).await.err(),
        Some(CallError::OutcomeUnknown)
    );
    assert_eq!(p.hits(), [1, 1, 1, 1]);
    assert_eq!(control.close(), 0);
}

#[tokio::test]
async fn active_sends_release_independently() {
    let (opts, control, p) = Provider::options(Cut::Pending);
    let mut active = vec![];
    for _ in 0..2 {
        let cancel = Cancellation::new();
        let call = open(CallOptions {
            cancellation: cancel.clone(),
            ..opts.clone()
        })
        .await;
        bounded(p.started.notified()).await;
        active.push((call, cancel));
    }
    assert_eq!(control.close(), 2);
    rejected(opts).await;
    assert_eq!(control.close(), 2);
    while let Some((s, stop)) = active.pop() {
        stop.cancel();
        assert_eq!(bounded(s.finish()).await.err(), Some(CallError::Cancelled));
        assert_eq!(control.close(), active.len());
    }
    assert_eq!(p.hits(), [2, 2, 2, 2]);
}

#[tokio::test]
async fn dropping_last_controller_does_not_stop_existing_send() {
    let (opts, control, p) = Provider::options(Cut::Pending);
    let last = control.clone();
    drop(control);
    let call = open(opts.clone()).await;
    bounded(p.started.notified()).await;
    drop(last);
    rejected(opts.clone()).await;
    assert_eq!(p.hits(), [1, 1, 1, 0]);
    assert_eq!(call.monitor().snapshot().stage, Stage::Sending);
    opts.cancellation.cancel();
    assert_eq!(
        bounded(call.finish()).await.err(),
        Some(CallError::Cancelled)
    );
    rejected(CallOptions {
        cancellation: Cancellation::new(),
        ..opts
    })
    .await;
    assert_eq!(p.hits(), [1, 1, 1, 1]);
}

#[tokio::test]
async fn direct_record_keeps_error_then_refuses_even_an_unpolled_future() {
    let (opts, control, p) = Provider::options(Cut::RecordError);
    let model = model();
    let body = json!(ORIGINAL);
    let make = || Prepared {
        call_id: "direct",
        attempt: 1,
        model: model.id(),
        body: &body,
    };
    let recorder = opts.recorder.unwrap();
    assert_eq!(
        bounded(recorder.record(make())).await,
        Err(CallError::Unavailable)
    );
    let delayed = recorder.record(make());
    assert_eq!(control.close(), 0);
    assert_eq!(bounded(delayed).await, Err(CallError::Cancelled));
    assert_eq!(p.hits(), [0, 1, 0, 0]);
}

#[tokio::test]
async fn sdk_errors_preserve_the_failed_stage() {
    for (cut, expected, sends) in [
        (Cut::RecordError, CallError::Recording, 0),
        (Cut::RecordTimeout, CallError::Timeout, 0),
        (Cut::RecordPanic, CallError::Protocol, 0),
        (Cut::Pending, CallError::Timeout, 1),
        (Cut::Idle, CallError::IdleTimeout, 1),
    ] {
        let (mut opts, control, p) = Provider::options(cut);
        let short = Duration::from_millis(200);
        if p.cut == Cut::Idle {
            opts.idle_timeout = short;
        } else {
            opts.timeout = short;
        }
        let call = open(opts.clone()).await;
        let monitor = call.monitor();
        assert_eq!(bounded(call.finish()).await.err(), Some(expected.clone()));
        assert_eq!(monitor.snapshot().stage, Stage::Finished(Err(expected)));
        assert_eq!(control.close(), 0);
        rejected(opts).await;
        assert_eq!(p.hits(), [1, 1, sends, 1]);
    }
}

#[tokio::test]
async fn synchronous_prepare_unwinds_without_leaking_a_borrow() {
    let (opts, control, p) = Provider::options(Cut::PreparePanic);
    let task = tokio::spawn(async move { stream(&model(), Context::user(ORIGINAL), opts).await });
    assert!(bounded(task).await.err().unwrap().is_panic());
    assert_eq!(control.close(), 0);
    assert_eq!(p.hits(), [1, 0, 0, 0]);
}

#[tokio::test]
async fn revoke_waits_for_cancellation_and_rechecks_local_exit() {
    let (opts, control, p) = Provider::options(Cut::Pending);
    let call = open(opts.clone()).await;
    let monitor = call.monitor();
    let result = revoke(&p.started, &control, opts.cancellation, call, WAIT).await;
    assert_eq!(result, Ok(()));
    assert_eq!(
        monitor.snapshot().stage,
        Stage::Finished(Err(CallError::Cancelled))
    );
    assert_eq!(control.close(), 0);
    assert_eq!(p.hits(), [1, 1, 1, 1]);
}

#[test]
fn stream_drop_and_missed_deadlines_do_not_prove_cleanup() {
    use tokio::runtime::Builder;
    // Pause the single-thread worker while the host continues to run its own timer.
    let runtime = || Builder::new_current_thread().enable_time().build().unwrap();
    let worker = runtime();
    let host = runtime();
    for failure in [
        None,
        Some(Unconfirmed::StartTimeout),
        Some(Unconfirmed::FinishTimeout),
    ] {
        let (opts, control, p) = Provider::options(Cut::Pending);
        let call = worker.block_on(async {
            let call = open(opts.clone()).await;
            bounded(p.started.notified()).await;
            call
        });
        let monitor = call.monitor();
        if let Some(expected) = failure {
            if expected == Unconfirmed::FinishTimeout {
                p.started.notify_one();
            }
            let result = host.block_on(revoke(
                &p.started,
                &control,
                opts.cancellation.clone(),
                call,
                Duration::from_millis(50),
            ));
            assert_eq!(
                expected.message(),
                if expected == Unconfirmed::StartTimeout {
                    "等待发送启动超时。"
                } else {
                    "等待取消确认超时。"
                }
            );
            assert_eq!(result, Err(expected));
            assert!(opts.cancellation.is_cancelled());
        } else {
            drop(call);
        }
        assert_eq!(
            monitor.snapshot().stage,
            Stage::Finished(Err(CallError::Cancelled))
        );
        assert_eq!(p.hits(), [1, 1, 1, 1]);
        assert_eq!(control.close(), 1);
        worker.block_on(bounded(async {
            while control.close() != 0 {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        }));
        assert_eq!(p.hits(), [1, 1, 1, 1]);
    }
}

#[tokio::test(flavor = "current_thread")]
async fn host_sees_retry_before_closing() {
    for revoke in [true, false] {
        let (mut options, control, p) = Provider::options(Cut::Allowed);
        let (tx, mut trace) = tokio::sync::mpsc::channel(10);
        options.trace = Some(tx);
        let s = open(options).await;
        let monitor = s.monitor();
        let event = bounded(async {
            loop {
                let event = trace.recv().await.unwrap();
                if event.stage == Stage::Retry {
                    break event;
                }
            }
        })
        .await;
        // No yield between observing the worker in backoff and revoking.
        let now = monitor.snapshot();
        assert_eq!(now.call_id, event.call_id);
        assert_eq!((event.attempt, now.attempt), (1, 1));
        assert_eq!(now.retry().unwrap().next_attempt, 2);
        assert_eq!(p.hits(), [1, 1, 1, 0]);
        if revoke {
            assert_eq!(control.close(), 0);
            assert_eq!(bounded(s.finish()).await.err(), Some(CallError::Cancelled));
            assert_eq!(p.hits(), [1, 1, 1, 1]);
        } else {
            assert_eq!(bounded(s.finish()).await.unwrap().text, "已核对");
            assert_eq!(p.hits(), [2, 2, 2, 1]);
        }
        assert_eq!(control.close(), 0);
        let end = monitor.snapshot();
        assert_eq!(end.attempt, 2);
        assert_eq!(
            end.stage,
            Stage::Finished(if revoke {
                Err(CallError::Cancelled)
            } else {
                Ok(Stop::Complete)
            })
        );
    }
}

#[tokio::test]
async fn failed_checks_cannot_confirm_local_exit() {
    // Even a ready signal cannot stand in for a live borrow.
    let (opts, control, p) = Provider::options(Cut::Lost);
    let call = open(opts.clone()).await;
    p.started.notify_one();
    let result = revoke(&p.started, &control, opts.cancellation, call, WAIT).await;
    assert_eq!(result, Err(Unconfirmed::CountMismatch));

    // A mismatched cancellation handle cannot turn a lost receipt into success.
    let (opts, control, p) = Provider::options(Cut::DelayedLoss);
    let call = open(opts).await;
    let wrong = Cancellation::new();
    let release = async {
        wrong.cancelled().await;
        p.release.notify_one();
    };
    let stop = revoke(&p.started, &control, wrong.clone(), call, WAIT);
    let (result, ()) = bounded(async { tokio::join!(stop, release) }).await;
    assert_eq!(result, Err(Unconfirmed::UnexpectedResult));
    assert_eq!(control.close(), 0);
    assert_eq!(p.hits(), [1, 1, 1, 1]);
}
