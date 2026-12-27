//! 故障注入只在测试中使用。故意不转发终态通知，其余工作仍经过原门。
use super::*;
use loushang::{
    ai::{CallError, Recorder},
    harness::governance::{Recording, Sampling},
};

struct LostNotice<'a>(&'a mut dyn Recording);
impl Recording for LostNotice<'_> {
    fn bind(&mut self, sample: Sampling<'_>) -> Result<Arc<dyn Recorder>, Failure> {
        Ok(Arc::new(PrepareOnly(self.0.bind(sample)?)))
    }
}

struct PrepareOnly(Arc<dyn Recorder>);
#[async_trait::async_trait]
impl Recorder for PrepareOnly {
    async fn record(&self, input: ai::Prepared<'_>) -> Result<(), CallError> {
        self.0.record(input).await
    }

    async fn record_attempt(
        &self,
        request: ai::Request<'_>,
        input: ai::Prepared<'_>,
    ) -> Result<(), CallError> {
        self.0.record_attempt(request, input).await
    }
}

#[test]
fn rejects_stale_or_missing_grants_and_both_replaced_roots() {
    let (sessions, data, control) = (private().unwrap(), private().unwrap(), private().unwrap());
    let sends = Arc::new(AtomicUsize::new(0));
    let desk = run_once(sessions.path(), data.path(), control.path(), sends.clone()).unwrap();
    let (d, c) = (
        File::open(data.path()).unwrap(),
        File::open(control.path()).unwrap(),
    );
    for grant in [
        None,
        Some(Assignment {
            generation: 6,
            ..READ_GRANT
        }),
        Some(Assignment {
            work: "other",
            ..READ_GRANT
        }),
        Some(Assignment {
            source: [1; 32],
            ..READ_GRANT
        }),
        Some(Assignment {
            phase: "publish",
            ..READ_GRANT
        }),
    ] {
        let error = desk.inspect(grant, &d, &c).err().unwrap();
        assert_eq!(error.to_string(), "未获原工作、来源、控制代次和阶段的读权");
    }
    let other = private().unwrap();
    let replacement = File::open(other.path()).unwrap();
    for (data, control) in [(&d, &replacement), (&replacement, &c)] {
        let error = desk.inspect(Some(READ_GRANT), data, control).err().unwrap();
        assert_eq!(error.to_string(), "不是原先登记的两个目录");
    }
    let history = desk.inspect(Some(READ_GRANT), &d, &c).unwrap();
    desk.reconcile(&history).unwrap();
    assert_eq!(sends.load(Ordering::Relaxed), 2);
}

#[test]
fn closure_failure_preserves_the_original_work_and_confirmed_attempts() {
    let (sessions, data, control) = (private().unwrap(), private().unwrap(), private().unwrap());
    let (d, c) = (
        File::open(data.path()).unwrap(),
        File::open(control.path()).unwrap(),
    );
    let (source, policy) = Source::pair(host::APPROVED);
    let lease = policy.lease().unwrap();
    let sends = Arc::new(AtomicUsize::new(0));
    let (data_root, control_root, counter) = (&d, &c, &sends);
    let saved = Worker::run(|worker| async move {
        let (mut desk, journal) = Desk::register(ORIGINAL, data_root, control_root).unwrap();
        assert!(desk.returned.is_none());
        let (mut task, mut gate) = host::Task::prepare(
            &worker,
            source,
            lease,
            sessions.path(),
            journal,
            counter.clone(),
        )
        .unwrap();
        let result = task.run(&mut LostNotice(&mut gate)).await;
        desk.accept(gate.retire().await.unwrap(), result);
        desk
    })
    .unwrap();
    drop(policy);

    let history = saved.inspect(Some(READ_GRANT), &d, &c).unwrap();
    let reason = saved.reconcile(&history).unwrap_err().to_string();
    assert!(reason.contains("缺少原终态"));
    let returned = saved.returned.as_ref().unwrap();
    assert!(
        matches!(&returned.result, Ok(Start::Finished(report)) if report.exit == Exit::Complete)
    );
    assert_eq!(returned.gate_fault, None);
    assert_eq!(returned.closure_fault, Some(Error::MissingReport));
    assert!(returned.pending.is_none());
    assert!(returned.end == Some(history.observed()));
    assert_eq!(history.observed().number, 2);
    assert_eq!(returned.receipts.len(), 2);
    let mut before = saved.start.prepared;
    for (number, (intent, at)) in (1..=2).zip(&returned.receipts) {
        intent
            .verify(history.preparations(), before, *at, number)
            .unwrap();
        assert!(history.outcome(*at).unwrap().is_none());
        before = *at;
    }
    assert_eq!(sends.load(Ordering::Relaxed), 2);
}
