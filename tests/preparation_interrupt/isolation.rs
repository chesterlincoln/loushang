//! 真正的 AI 准备值。宿主独立计时且能在工作线程投影期间发出取消。
use super::*;
use std::time::Instant;
use tokio::sync::Notify;

const SIZE: usize = 24 << 20;

#[derive(Default)]
struct Large {
    started: Notify,
    ticks: AtomicUsize,
    sent: AtomicUsize,
}
struct Adapter(Arc<Large>);

#[async_trait::async_trait]
impl ai::Adapter for Adapter {
    fn prepare(&self, _: ai::Request<'_>) -> Result<Value, CallError> {
        Ok(Value::String("x".repeat(SIZE)))
    }
    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), CallError> {
        self.0.sent.fetch_add(1, Ordering::SeqCst);
        assert_eq!(body.as_str().unwrap().len(), SIZE);
        out.emit(ai::Part::Text("ok".into())).await?;
        out.emit(ai::Part::End(ai::Stop::Complete)).await
    }
}

struct Meter<'a>(&'a mut Gate<Audit>, Arc<Large>);
struct Timed(Arc<dyn Recorder>, Arc<Large>);

impl Recording for Meter<'_> {
    fn bind(&mut self, site: Sampling<'_>) -> Result<Arc<dyn Recorder>, Failure> {
        Ok(Arc::new(Timed(self.0.bind(site)?, self.1.clone())))
    }
}
#[async_trait::async_trait]
impl Recorder for Timed {
    async fn record(&self, _: ai::Prepared<'_>) -> Result<(), CallError> {
        Err(CallError::Recording)
    }
    async fn record_attempt(
        &self,
        input: ai::Request<'_>,
        p: ai::Prepared<'_>,
    ) -> Result<(), CallError> {
        assert_eq!(p.body.as_str().unwrap().len(), SIZE);
        let start = Instant::now();
        let before = self.1.ticks.load(Ordering::SeqCst);
        self.1.started.notify_one();
        let mut pending = self.0.record_attempt(input, p);
        std::future::poll_fn(|cx| {
            let first = pending.as_mut().poll(cx);
            assert!(first.is_pending());
            let ticks = self.1.ticks.load(Ordering::SeqCst);
            eprintln!(
                "24 MiB first poll {:?}, host ticks {ticks}",
                start.elapsed()
            );
            assert!(ticks > before, "host stalled during capture");
            std::task::Poll::Ready(())
        })
        .await;
        pending.await
    }
}

#[tokio::test(flavor = "current_thread")]
async fn host_keeps_ticking_and_can_cancel_during_large_projection() {
    for cancel in [false, true] {
        let trace = Arc::new(Large::default());
        let shared = trace.clone();
        let opts = ai::CallOptions::with_adapter(Adapter(shared.clone()));
        let stop = opts.cancellation.clone();
        let (done, mut result) = oneshot::channel();
        let thread = std::thread::spawn(move || {
            let report = Worker::run(|worker| async move {
                let (_roots, journal) = Roots::new();
                let mut gate = Audit::default().gate(&worker, journal);
                let mut visit = Visit::start();
                let exit = visit.run(&mut Meter(&mut gate, shared), opts).await;
                visit.assert_owned();
                let retired = gate.retire().await.unwrap();
                visit.release();
                (exit, retired.failure, retired.journal.confirmed().count)
            })
            .unwrap();
            done.send(report).unwrap();
        });
        timeout(WAIT, trace.started.notified()).await.unwrap();
        let (exit, failure, count) = timeout(Duration::from_secs(90), async {
            loop {
                tokio::select! {
                    report = &mut result => break report.unwrap(),
                    _ = tokio::time::sleep(Duration::from_millis(5)) => {
                        if cancel { stop.cancel(); }
                        trace.ticks.fetch_add(1, Ordering::SeqCst);
                    }
                }
            }
        })
        .await
        .unwrap();
        thread.join().unwrap();
        eprintln!("24 MiB cancel={cancel}, exit={exit:?} failure={failure:?} confirmed={count}");
        assert_eq!(trace.sent.load(Ordering::SeqCst), usize::from(!cancel));
        assert_eq!(count, 1);
        if cancel {
            assert_eq!(exit, Exit::Failed(Failure::Cancelled));
            assert_eq!(failure, Some(Fault::Interrupted));
        } else {
            assert_eq!(exit, Exit::Complete);
            assert_eq!(failure, None);
        }
    }
}

#[tokio::test]
async fn another_executor_cannot_use_the_worker_ticket() {
    let (_roots, mut gate, recorder) = std::thread::spawn(|| {
        Worker::run(|worker| async move {
            let (roots, journal) = Roots::new();
            let mut gate = Audit::default().gate(&worker, journal);
            let recorder = probe(&mut gate).await.unwrap();
            (roots, gate, recorder)
        })
        .unwrap()
    })
    .join()
    .unwrap();
    assert_eq!(
        attempt(&*recorder, &model(), "wrong", 1, "a").await,
        Err(CallError::Recording)
    );
    let retired = gate.retire().await.unwrap();
    assert_eq!(retired.journal.confirmed().count, 0);
    assert_eq!(retired.failure, Some(Fault::Invalid));
}

#[tokio::test]
async fn cannot_reuse_the_supervisor_runtime() {
    assert!(Worker::run(|_| async {}).is_err());
}

#[test]
fn another_thread_cannot_capture_even_with_a_live_runtime_handle() {
    Worker::run(|worker| async move {
        let (_roots, journal) = Roots::new();
        let mut gate = Audit::default().gate(&worker, journal);
        let ticket = probe(&mut gate).await.unwrap();
        let handle = tokio::runtime::Handle::current();
        let result = std::thread::spawn(move || {
            handle.block_on(attempt(&*ticket, &model(), "wrong-thread", 1, "a"))
        })
        .join()
        .unwrap();
        assert_eq!(result, Err(CallError::Recording));
        let retired = gate.retire().await.unwrap();
        assert_eq!(retired.failure, Some(Fault::Invalid));
        assert!(retired.authority.intents.is_empty());
        assert_eq!(retired.journal.confirmed().count, 0);
    })
    .unwrap();
}
