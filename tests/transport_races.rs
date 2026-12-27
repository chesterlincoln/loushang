//! AI42 · 通过公开调用控制报告、终态及发送工作退出的先后。
use loushang::ai::*;
use serde_json::Value;
use std::{
    sync::{Arc, Mutex, mpsc as blocking},
    time::Duration,
};
use tokio::{sync::mpsc, time};

const LIMIT: Duration = Duration::from_secs(5);

async fn bounded<T>(work: impl Future<Output = T>) -> T {
    time::timeout(LIMIT, work).await.expect("调用或释放超时")
}

#[derive(Debug, PartialEq)]
enum Notice {
    Holding,
    ReturnedFromReport,
    Terminal(String, u16, Result<Stop, CallError>, Vec<Transport>),
}

struct Audit(mpsc::Sender<Notice>);

#[async_trait::async_trait]
impl Recorder for Audit {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        Ok(())
    }

    fn finished_with_transport(&self, outcome: Outcome<'_>, attempts: &[Transport]) {
        let _ = self.0.try_send(Notice::Terminal(
            outcome.call_id.to_owned(),
            outcome.attempts,
            outcome.result,
            attempts.to_vec(),
        ));
    }
}

enum Action {
    Hold {
        early: Option<Transport>,
        release: Mutex<blocking::Receiver<()>>,
    },
    Refuse,
    Stall,
}

struct Service {
    action: Action,
    notices: mpsc::Sender<Notice>,
}

#[async_trait::async_trait]
impl Adapter for Service {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }

    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        match &self.action {
            Action::Hold { early, release } => {
                if let Some(fact) = early {
                    out.report_transport(*fact);
                }
                // 保持在同一次 poll 内，让另一个线程先丢弃流，再放行迟到报告。
                self.notices.try_send(Notice::Holding).unwrap();
                release.lock().unwrap().recv_timeout(LIMIT).unwrap();
                out.report_transport(Transport::HttpStatus(503));
                self.notices.try_send(Notice::ReturnedFromReport).unwrap();
                Err(CallError::Unavailable)
            }
            Action::Refuse => {
                out.report_transport(Transport::ConnectFailed);
                Err(CallError::Unavailable)
            }
            Action::Stall => {
                out.report_transport(Transport::HttpStatus(200));
                out.emit(Part::Text("partial".into())).await?;
                std::future::pending().await
            }
        }
    }
}

async fn open(action: Action, options: CallOptions) -> (ReplyStream, mpsc::Receiver<Notice>) {
    let catalog = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    let (tx, rx) = mpsc::channel(8);
    let options = CallOptions {
        recorder: Some(Arc::new(Audit(tx.clone()))),
        adapter: Some(Arc::new(Service {
            action,
            notices: tx,
        })),
        max_attempts: 3,
        ..options
    };
    let stream = bounded(stream(model, Context::user("title"), options))
        .await
        .unwrap();
    (stream, rx)
}

async fn terminal(
    rx: &mut mpsc::Receiver<Notice>,
    monitor: &CallMonitor,
    error: CallError,
    fact: Transport,
) {
    let snapshot = monitor.snapshot();
    assert_eq!(snapshot.attempt, 1);
    assert_eq!(snapshot.stage, Stage::Finished(Err(error.clone())));
    let expected = Notice::Terminal(snapshot.call_id, 1, Err(error), vec![fact]);
    assert_eq!(bounded(rx.recv()).await, Some(expected));
}

// 只有适配器与记录器持有发送端。保持监控可读，核对两者均已释放且没有重复回执。
async fn released(mut rx: mpsc::Receiver<Notice>, monitor: &CallMonitor) {
    let frozen = monitor.snapshot();
    assert_eq!(bounded(rx.recv()).await, None);
    assert_eq!(monitor.snapshot(), frozen);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn drop_seals_while_send_is_still_running() {
    for early in [Some(Transport::HttpStatus(200)), None] {
        let (resume, release) = blocking::channel();
        let action = Action::Hold {
            early,
            release: Mutex::new(release),
        };
        let (reply, mut rx) = open(action, CallOptions::default()).await;
        let monitor = reply.monitor();
        assert_eq!(bounded(rx.recv()).await, Some(Notice::Holding));
        drop(reply);
        let fact = early.unwrap_or(Transport::Unknown);
        terminal(&mut rx, &monitor, CallError::Cancelled, fact).await;
        let frozen = monitor.snapshot();
        resume.send(()).unwrap();
        assert_eq!(bounded(rx.recv()).await, Some(Notice::ReturnedFromReport));
        released(rx, &monitor).await;
        assert_eq!(monitor.snapshot(), frozen);
    }
}

#[tokio::test(start_paused = true)]
async fn cancelling_backoff_keeps_only_the_attempt_that_actually_started() {
    let (tx, mut trace) = mpsc::channel(9);
    let options = CallOptions {
        trace: Some(tx),
        ..Default::default()
    };
    let cancel = options.cancellation.clone();
    let (reply, mut rx) = open(Action::Refuse, options).await;
    let monitor = reply.monitor();
    for stage in [Stage::Preparing, Stage::Sending, Stage::Retry] {
        let event = bounded(trace.recv()).await.unwrap();
        assert_eq!((event.attempt, event.stage), (1, stage));
    }
    assert_eq!(monitor.snapshot().retry().unwrap().next_attempt, 2);
    cancel.cancel();
    assert_eq!(bounded(reply.finish()).await, Err(CallError::Cancelled));
    terminal(
        &mut rx,
        &monitor,
        CallError::Cancelled,
        Transport::ConnectFailed,
    )
    .await;
    let end = bounded(trace.recv()).await.unwrap();
    assert_eq!(end.stage, Stage::Finished(Err(CallError::Cancelled)));
    assert_eq!(bounded(trace.recv()).await, None);
    released(rx, &monitor).await;
}

#[tokio::test(start_paused = true)]
async fn timeouts_preserve_the_status_seen_before_the_partial_reply() {
    let first = Duration::from_secs(2);
    let later = Duration::from_secs(20);
    for (timeout, idle_timeout, error) in [
        (first, later, CallError::Timeout),
        (later, first, CallError::IdleTimeout),
    ] {
        let options = CallOptions {
            timeout,
            idle_timeout,
            ..Default::default()
        };
        let (mut reply, mut rx) = open(Action::Stall, options).await;
        let monitor = reply.monitor();
        assert_eq!(
            bounded(reply.next()).await,
            Some(Event::Text("partial".into()))
        );
        time::advance(first).await;
        assert_eq!(bounded(reply.finish()).await, Err(error.clone()));
        terminal(&mut rx, &monitor, error, Transport::HttpStatus(200)).await;
        released(rx, &monitor).await;
    }
}
