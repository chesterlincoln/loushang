use loushang::{agent::*, ai::*};
use serde_json::Value;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::SeqCst},
};
use tokio::sync::Notify;
use tokio::time::{Duration, timeout};

#[derive(Default, Clone)]
struct Service {
    starts: Arc<AtomicUsize>,
    active: Arc<AtomicUsize>,
    ready: Arc<Notify>,
    wait: bool,
}

struct Guard(Arc<AtomicUsize>);
impl Drop for Guard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, SeqCst);
    }
}

#[async_trait::async_trait]
impl Adapter for Service {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        self.starts.fetch_add(1, SeqCst);
        self.active.fetch_add(1, SeqCst);
        let _release = Guard(self.active.clone());
        out.emit(Part::Text("draft".into())).await?;
        self.ready.notify_one();
        if self.wait {
            std::future::pending::<()>().await;
        }
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[derive(Default)]
struct Session {
    service: Service,
    local: Cancellation,
    prepared: usize,
    commits: usize,
    plain: bool,
    cancel_at_preview: bool,
    cancel_at_commit: bool,
    reject_record: bool,
}

#[async_trait::async_trait]
impl Host for Session {
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        self.prepared += 1;
        let fixture = include_str!("../data/lab.json").replace(
            "\"stream\": true",
            if self.plain {
                "\"stream\": false"
            } else {
                "\"stream\": true"
            },
        );
        let model = CatalogLayers {
            user: &[&fixture],
            project: &[],
        }
        .build()
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone();
        assert_eq!(model.capabilities().stream, !self.plain);
        let mut options = CallOptions::with_adapter(self.service.clone());
        options.cancellation = self.local.clone();
        if self.reject_record {
            options.recorder = Some(Arc::new(CancelAfterReceipt(self.local.clone())));
        }
        Ok(Sample {
            model,
            context: Context::user("status"),
            options,
        })
    }
    fn display(&mut self, event: Event) {
        if self.cancel_at_preview && matches!(event, Event::Text(_)) {
            self.local.cancel();
        }
    }
    async fn commit(&mut self, _: &Reply) -> Result<(), Failure> {
        self.commits += 1;
        if self.cancel_at_commit {
            self.local.cancel();
        }
        Ok(())
    }
    async fn execute(&mut self, _: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        panic!("unexpected tool")
    }
}

#[tokio::test]
async fn cancelled_before_prepare_or_send_does_not_count_a_turn() {
    for local in [true, false] {
        let mut s = Session::default();
        let global = Cancellation::new();
        if local {
            s.local.cancel()
        } else {
            global.cancel()
        }
        let report = run(&mut s, Limits::default(), global.clone()).await;
        assert_eq!(s.service.starts.load(SeqCst), 0);
        assert_eq!(
            report,
            Report {
                turns: 0,
                tools: 0,
                exit: Exit::Failed(Failure::Cancelled)
            }
        );
        assert_eq!(s.prepared, usize::from(local));
        assert_eq!(s.commits, 0);
        assert_eq!(s.local.is_cancelled(), local);
        assert_eq!(global.is_cancelled(), !local);
    }
}

#[tokio::test]
async fn both_cancellation_sources_reap_stream_and_nonstream_transports() {
    for plain in [false, true] {
        for local in [true, false] {
            let mut s = Session {
                service: Service {
                    wait: true,
                    ..Service::default()
                },
                plain,
                ..Session::default()
            };
            let global = Cancellation::new();
            let requested = if local {
                s.local.clone()
            } else {
                global.clone()
            };
            let ready = s.service.ready.clone();
            let (report, ()) = timeout(Duration::from_secs(3), async {
                tokio::join!(run(&mut s, Limits::default(), global.clone()), async {
                    ready.notified().await;
                    requested.cancel();
                })
            })
            .await
            .unwrap();
            assert_eq!(
                report,
                Report {
                    turns: 1,
                    tools: 0,
                    exit: Exit::Failed(Failure::Cancelled)
                }
            );
            assert_eq!(s.service.active.load(SeqCst), 0);
            assert_eq!(s.service.starts.load(SeqCst), 1);
            assert_eq!(s.commits, 0);
            assert_eq!(s.local.is_cancelled(), local);
            assert_eq!(global.is_cancelled(), !local);
        }
    }
}

#[tokio::test]
async fn preview_is_revocable_but_committed_text_is_final() {
    for preview in [true, false] {
        let mut s = Session {
            cancel_at_preview: preview,
            cancel_at_commit: !preview,
            ..Session::default()
        };
        let report = run(&mut s, Limits::default(), Cancellation::new()).await;
        assert_eq!(
            report.exit,
            if preview {
                Exit::Failed(Failure::Cancelled)
            } else {
                Exit::Complete
            }
        );
        assert_eq!(s.commits, usize::from(!preview));
    }
}

#[tokio::test]
async fn no_budget_never_prepares_even_when_cancelled() {
    let mut host = Session::default();
    let signal = Cancellation::new();
    signal.cancel();
    let report = run(&mut host, Limits { turns: 0, tools: 1 }, signal).await;
    assert_eq!(
        report,
        Report {
            turns: 0,
            tools: 0,
            exit: Exit::Budget
        }
    );
    assert_eq!(host.prepared, 0);
}

struct CancelAfterReceipt(Cancellation);
#[async_trait::async_trait]
impl Recorder for CancelAfterReceipt {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        Err(CallError::Recording)
    }
    fn finished(&self, _: Outcome<'_>) {
        self.0.cancel()
    }
}

#[tokio::test]
async fn confirmed_recording_failure_precedes_later_cancellation() {
    let mut host = Session {
        reject_record: true,
        ..Session::default()
    };
    let report = run(&mut host, Limits::default(), Cancellation::new()).await;
    assert_eq!(
        report.exit,
        Exit::Failed(Failure::Model(CallError::Recording))
    );
    assert!(host.local.is_cancelled());
    assert_eq!(host.service.starts.load(SeqCst), 0);
    assert_eq!(host.commits, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn non_streaming_run_closes_a_waiting_observer_without_a_preview() {
    let mut host = Session {
        plain: true,
        ..Default::default()
    };
    let (task, mut observer) = loushang::agent::observe(
        &mut host,
        Limits::default(),
        Cancellation::new(),
        EntryPoint::Run,
    );
    let (tx, rx) = tokio::sync::oneshot::channel();
    let reader = tokio::spawn(async move {
        let first = observer.next().await.unwrap();
        assert_eq!(first.phase, Phase::Ready);
        tx.send(()).unwrap();
        let mut phases = vec![];
        while let Some(event) = observer.next().await {
            phases.push(event.phase);
        }
        (phases, observer.snapshot())
    });
    rx.await.unwrap();
    let report = task.await;
    let (phases, last) = timeout(Duration::from_secs(5), reader)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        phases,
        [
            Phase::Started,
            Phase::Preparing,
            Phase::Sampling,
            Phase::ReplyCommitted(Stop::Complete),
            Phase::Finished(Exit::Complete)
        ]
    );
    assert_eq!(
        (last.turns, last.tools, last.phase),
        (report.turns, report.tools, Phase::Finished(report.exit))
    );
    assert_eq!(host.commits, 1);
}
