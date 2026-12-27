use super::*;
use std::{
    sync::mpsc,
    task::{Context, Waker},
    time::Duration,
};
use tokio::{sync::oneshot, time::timeout};

const WAIT: Duration = Duration::from_secs(10);

fn notify(ticket: &dyn Recorder, call_id: &str) {
    ticket.finished_with_transport(
        ai::Outcome {
            call_id,
            attempts: 1,
            result: Ok(ai::Stop::Complete),
            usage: &ai::Usage::default(),
        },
        &[ai::Transport::Response],
    );
}

fn poll_once(future: std::pin::Pin<&mut impl Future>) {
    assert!(
        future
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending()
    );
}

fn before_close(gate: &Gate<Counter>, hook: impl FnOnce() + Send + 'static) {
    let mut slot = gate.slot.try_lock().unwrap();
    slot.as_mut().unwrap().reports.before_close = Some(Box::new(hook));
}

fn pause(gate: &Gate<Counter>) -> (oneshot::Receiver<()>, mpsc::Sender<()>) {
    let (signal, entered) = oneshot::channel();
    let (release, wait) = mpsc::channel();
    before_close(gate, move || {
        signal.send(()).unwrap();
        wait.recv_timeout(2 * WAIT).unwrap();
    });
    (entered, release)
}

#[test]
fn cancelling_the_retirement_wait_neither_reopens_admission_nor_releases_the_lease() {
    Worker::run(|worker| async move {
        let task = Task::new();
        let (mut gate, permission, calls) = gate(&worker, task.writer(), false);
        let ticket = gate.bind(task.sample()).unwrap();
        task.prepare(&*ticket, "accepted").await.unwrap();
        notify(&*ticket, "accepted");
        let (entered, release) = pause(&gate);
        poll_once(std::pin::pin!(gate.retire()));
        timeout(WAIT, entered).await.unwrap().unwrap();
        poll_once(std::pin::pin!(permission.revoke()));
        assert!(permission.lease().is_none());
        assert_eq!(gate.bind(task.sample()).err(), Some(Failure::Storage));
        assert_eq!(
            task.prepare(&*ticket, "late").await,
            Err(CallError::Recording)
        );
        release.send(()).unwrap();
        // 即使实际工作已退出，放弃等待仍不会交出写者或重新开放准入。
        drop(timeout(WAIT, gate.slot.lock()).await.unwrap());
        poll_once(std::pin::pin!(permission.revoke()));
        assert_eq!(gate.bind(task.sample()).err(), Some(Failure::Storage));
        assert_eq!(
            task.prepare(&*ticket, "late").await,
            Err(CallError::Recording)
        );
        let retired = timeout(WAIT, gate.retire()).await.unwrap().unwrap();
        timeout(WAIT, permission.revoke()).await.unwrap();
        assert!(gate.retire().await.is_none());
        calls.check(1);
        assert_eq!(retired.failure, None);
        assert_eq!(retired.journal.closure_error(), None);
        assert_eq!(retired.journal.revision().unwrap().number, 2);
    })
    .unwrap();
}

#[test]
fn abandoned_preparation_and_failed_previous_closure_keep_both_diagnostics() {
    Worker::run(|worker| async move {
        let task = Task::new();
        let (mut gate, permission, _) = gate(&worker, task.writer(), false);
        let first = gate.bind(task.sample()).unwrap();
        task.prepare(&*first, "missing").await.unwrap();
        let second = gate.bind(task.sample()).unwrap();
        let (entered, release) = pause(&gate);
        let mut attempt = Box::pin(task.prepare(&*second, "next"));
        poll_once(attempt.as_mut());
        timeout(WAIT, entered).await.unwrap().unwrap();
        drop(attempt);
        poll_once(std::pin::pin!(gate.retire()));
        poll_once(std::pin::pin!(permission.revoke()));
        release.send(()).unwrap();
        let retired = timeout(WAIT, gate.retire()).await.unwrap().unwrap();
        timeout(WAIT, permission.revoke()).await.unwrap();
        assert_eq!(retired.failure, Some(Fault::Interrupted));
        assert_eq!(retired.authority.intents, 1);
        assert_eq!(
            retired.journal.closure_error(),
            Some(journal::Error::MissingReport)
        );
        assert!(retired.journal.fenced());
        assert_eq!(retired.journal.revision().unwrap().number, 1);
    })
    .unwrap();
}

#[test]
fn later_notifications_cannot_rewrite_a_closed_call() {
    Worker::run(|worker| async move {
        let task = Task::new();
        let (mut gate, _, _) = gate(&worker, task.writer(), false);
        let first = gate.bind(task.sample()).unwrap();
        task.prepare(&*first, "first").await.unwrap();
        notify(&*first, "first");
        let second = gate.bind(task.sample()).unwrap();
        task.prepare(&*second, "second").await.unwrap();
        notify(&*first, "conflicting");
        notify(&*second, "second");
        // 两次无准备的绑定都不得挤掉上次真实准备。
        gate.bind(task.sample()).unwrap();
        gate.bind(task.sample()).unwrap();
        let retired = gate.retire().await.unwrap();
        assert_eq!(retired.failure, None);
        assert_eq!(retired.journal.closure_error(), None);
        let tip = retired.journal.revision().unwrap();
        assert_eq!(tip.number, 4);
        drop(retired.journal);
        notify(&*second, "after-retirement");
        let [data, control] = task.files();
        let history = journal::inspect_tracked([5; 32], tip, &data, &control).unwrap();
        for (count, expected) in [(1, "first"), (2, "second")] {
            let at = history.preparations().position(count).unwrap();
            let entry = history.outcome(at).unwrap().unwrap();
            assert_eq!(entry.outcome().call_id, expected);
            assert_eq!(entry.preparations().len(), 1);
            assert!(entry.preparations()[0] == at);
        }
    })
    .unwrap();
}

fn check_unresolved(retired: Retired<Counter>) {
    assert_eq!(retired.failure, None);
    assert_eq!(
        retired.journal.closure_error(),
        Some(journal::Error::Unconfirmed)
    );
    assert!(retired.journal.fenced());
    assert_eq!(retired.journal.revision().unwrap().number, 1);
}

#[test]
fn panicking_closer_is_not_a_successful_retirement() {
    Worker::run(|worker| async move {
        let task = Task::new();
        let (mut gate, _, _) = gate(&worker, task.writer(), false);
        let ticket = gate.bind(task.sample()).unwrap();
        task.prepare(&*ticket, "panic").await.unwrap();
        notify(&*ticket, "panic");
        before_close(&gate, || panic!("模拟阻塞任务退出"));
        check_unresolved(timeout(WAIT, gate.retire()).await.unwrap().unwrap());
        assert!(gate.retire().await.is_none());
    })
    .unwrap();
}

#[test]
fn panic_before_next_intent_does_not_retry_the_interrupted_close() {
    Worker::run(|worker| async move {
        let task = Task::new();
        let (mut gate, _, _) = gate(&worker, task.writer(), false);
        let first = gate.bind(task.sample()).unwrap();
        task.prepare(&*first, "previous").await.unwrap();
        notify(&*first, "previous");
        let next = gate.bind(task.sample()).unwrap();
        before_close(&gate, || panic!("模拟后续准备期间收尾退出"));
        assert_eq!(
            task.prepare(&*next, "next").await,
            Err(CallError::Recording)
        );
        let retired = timeout(WAIT, gate.retire()).await.unwrap().unwrap();
        assert_eq!(retired.failure, Some(Fault::Interrupted));
        assert_eq!(retired.authority.intents, 1);
        assert_eq!(
            retired.journal.closure_error(),
            Some(journal::Error::Unconfirmed)
        );
        assert!(retired.journal.fenced());
        assert_eq!(retired.journal.revision().unwrap().number, 1);
    })
    .unwrap();
}

#[test]
fn a_replacement_runtime_cannot_perform_local_closure() {
    let task = &Task::new();
    let mut gate = Worker::run(|worker| async move {
        let (mut gate, _, _) = gate(&worker, task.writer(), false);
        let ticket = gate.bind(task.sample()).unwrap();
        task.prepare(&*ticket, "gone").await.unwrap();
        notify(&*ticket, "gone");
        gate
    })
    .unwrap();
    Worker::run(|_| async move {
        check_unresolved(gate.retire().await.unwrap());
    })
    .unwrap();
}

#[test]
fn aborted_queued_task_does_not_drop_the_journal_or_claim_completion() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .max_blocking_threads(1)
        .build()
        .unwrap();
    Worker::execute(&runtime, |worker| async move {
        let task = Task::new();
        let (mut gate, permission, _) = gate(&worker, task.writer(), false);
        let ticket = gate.bind(task.sample()).unwrap();
        task.prepare(&*ticket, "queued").await.unwrap();
        notify(&*ticket, "queued");
        let (started, entered) = oneshot::channel();
        let (release, wait) = mpsc::channel();
        let other = tokio::task::spawn_blocking(move || {
            started.send(()).unwrap();
            wait.recv_timeout(2 * WAIT).unwrap();
        });
        timeout(WAIT, entered).await.unwrap().unwrap();
        poll_once(std::pin::pin!(gate.retire()));
        let Phase::Closing(job) = &gate.phase else {
            panic!("没有等待原收尾任务")
        };
        job.abort();
        poll_once(std::pin::pin!(permission.revoke()));
        release.send(()).unwrap();
        other.await.unwrap();
        check_unresolved(timeout(WAIT, gate.retire()).await.unwrap().unwrap());
        timeout(WAIT, permission.revoke()).await.unwrap();
        assert!(gate.retire().await.is_none());
    });
}
