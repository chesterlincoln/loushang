//! The host owns the wait. A cancellation request is not a completion receipt.
use loushang::{agent::*, ai::*};
use serde_json::Value;
use std::{
    future::Future,
    sync::{Arc, Mutex},
    task::Poll,
    time::Duration,
};
use tokio::sync::oneshot;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Enter,
    Awakened,
    Received,
    Released,
    PreparedByAdapter,
    Sent,
    Commit,
    Tool,
}
#[derive(Default, Clone)]
struct History(Arc<Mutex<Vec<Step>>>);
impl History {
    fn record(&self, step: Step) {
        self.0.lock().unwrap().push(step);
    }
    fn verify(&self, expected: &[Step]) {
        assert_eq!(&*self.0.lock().unwrap(), expected);
    }
}
struct Held(History);
impl Drop for Held {
    fn drop(&mut self) {
        self.0.record(Step::Released);
    }
}

#[async_trait::async_trait]
impl Adapter for History {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        self.record(Step::PreparedByAdapter);
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        self.record(Step::Sent);
        out.emit(Part::Text("ready".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[derive(Default)]
struct Input {
    trace: History,
    operation: Cancellation,
    request: Cancellation,
    wait: Option<oneshot::Receiver<Result<(), Failure>>>,
}
#[async_trait::async_trait]
impl Host for Input {
    async fn prepare(&mut self, turn: u16) -> Result<Sample, Failure> {
        assert_eq!(turn, 1);
        self.trace.record(Step::Enter);
        let _guard = Held(self.trace.clone());
        if let Some(resource) = self.wait.take() {
            let result = resource.await.unwrap();
            self.trace.record(Step::Received);
            result?;
        } else {
            self.operation.cancelled().await;
            self.trace.record(Step::Awakened);
            return Err(Failure::Cancelled);
        }
        let mut options = CallOptions::with_adapter(self.trace.clone());
        options.cancellation = self.request.clone();
        Ok(Sample {
            model: Catalog::from_json(include_str!("../data/lab.json"))
                .unwrap()
                .resolve("lab/writer")
                .unwrap()
                .clone(),
            context: Context::user("verify"),
            options,
        })
    }
    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        self.trace.record(Step::Commit);
        assert_eq!(reply.text, "ready");
        Ok(())
    }
    async fn execute(&mut self, _: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        self.trace.record(Step::Tool);
        Err(Failure::Policy)
    }
}

#[derive(Default)]
struct Notified(std::sync::atomic::AtomicBool);
impl Notified {
    fn reset(&self) {
        self.0.store(false, std::sync::atomic::Ordering::Release);
    }
}

impl std::task::Wake for Notified {
    fn wake(self: Arc<Self>) {
        self.0.store(true, std::sync::atomic::Ordering::Release);
    }
}

enum Scenario {
    Shared,
    Waiting,
    Failed,
    Normal,
}

async fn check(s: Scenario, exit: Exit, steps: &[Step]) {
    let (tx, rx) = oneshot::channel();
    let mut host = Input {
        wait: (!matches!(s, Scenario::Shared)).then_some(rx),
        ..Input::default()
    };
    let operation = host.operation.clone();
    let trace = host.trace.clone();
    let turns = u16::from(matches!(s, Scenario::Normal));
    let report = {
        let mut task = std::pin::pin!(run(
            &mut host,
            Limits { turns: 1, tools: 0 },
            operation.clone()
        ));
        // Poll exactly once at each handshake. No timer decides the order.
        let wake = Arc::new(Notified::default());
        let waker = std::task::Waker::from(wake.clone());
        let mut context = std::task::Context::from_waker(&waker);
        assert_eq!(task.as_mut().poll(&mut context), Poll::Pending);
        trace.verify(&[Step::Enter]);
        wake.reset();
        if !matches!(s, Scenario::Normal) {
            operation.cancel();
        }
        if !matches!(s, Scenario::Shared) {
            assert_eq!(task.as_mut().poll(&mut context), Poll::Pending);
            trace.verify(&[Step::Enter]);
            wake.reset();
            tx.send(if matches!(s, Scenario::Failed) {
                Err(Failure::Storage)
            } else {
                Ok(())
            })
            .unwrap();
        }
        assert!(wake.0.load(std::sync::atomic::Ordering::Acquire));
        tokio::time::timeout(Duration::from_secs(3), task)
            .await
            .unwrap()
    };
    assert_eq!(
        report,
        Report {
            turns,
            tools: 0,
            exit
        }
    );
    trace.verify(steps);
    assert!(!host.request.is_cancelled());
}

use Step::*;
#[tokio::test]
async fn cooperative_wait_must_finish_before_return() {
    check(
        Scenario::Shared,
        Exit::Failed(Failure::Cancelled),
        &[Enter, Awakened, Released],
    )
    .await;
}
#[tokio::test]
async fn cancelled_wait_must_receive_the_resource_or_the_actual_failure() {
    for (scenario, failure) in [
        (Scenario::Waiting, Failure::Cancelled),
        (Scenario::Failed, Failure::Storage),
    ] {
        check(
            scenario,
            Exit::Failed(failure),
            &[Enter, Received, Released],
        )
        .await;
    }
}

#[tokio::test]
async fn successful_resource_opens_exactly_one_call() {
    check(
        Scenario::Normal,
        Exit::Complete,
        &[Enter, Received, Released, PreparedByAdapter, Sent, Commit],
    )
    .await;
}

async fn verify_stopped(mut monitor: RunMonitor, report: Report) {
    let exit = Exit::Failed(Failure::Cancelled);
    assert_eq!(
        report,
        Report {
            turns: 0,
            tools: 0,
            exit: exit.clone()
        }
    );
    let phases = [
        Phase::Ready,
        Phase::Started,
        Phase::Preparing,
        Phase::Finished(exit),
    ];
    for (n, expected) in phases.into_iter().enumerate() {
        let event = monitor.next().await.unwrap();
        assert_eq!(event.sequence, n as u64);
        assert_eq!((event.phase, event.turns, event.tools), (expected, 0, 0));
    }
    assert!(monitor.next().await.is_none());
}

#[tokio::test]
async fn stopping_one_preparation_leaves_the_other_run_waiting() {
    let mut a = Input::default();
    let mut b = Input::default();
    let stop_a = a.operation.clone();
    let stop_b = b.operation.clone();
    let trace_b = b.trace.clone();
    {
        let (first, ma) = observe(&mut a, Limits::default(), stop_a.clone(), EntryPoint::Run);
        let (second, mb) = observe(&mut b, Limits::default(), stop_b.clone(), EntryPoint::Run);
        let mut first = std::pin::pin!(first);
        let mut second = std::pin::pin!(second);
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        assert!(first.as_mut().poll(&mut cx).is_pending());
        assert!(second.as_mut().poll(&mut cx).is_pending());
        assert_eq!(ma.snapshot().phase, Phase::Preparing);
        assert_eq!(mb.snapshot().phase, Phase::Preparing);
        stop_a.cancel();
        tokio::time::timeout(Duration::from_secs(3), async {
            verify_stopped(ma, first.await).await;
            assert!(!stop_b.is_cancelled());
            assert!(second.as_mut().poll(&mut cx).is_pending());
            trace_b.verify(&[Enter]);
            assert_eq!(mb.snapshot().phase, Phase::Preparing);
            stop_b.cancel();
            verify_stopped(mb, second.await).await;
        })
        .await
        .unwrap();
    }
    for trace in [&a.trace, &b.trace] {
        trace.verify(&[Enter, Awakened, Released]);
    }
}
