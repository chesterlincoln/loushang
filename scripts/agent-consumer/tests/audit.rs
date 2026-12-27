use desk::audit::{Audit, State::*, Zone::*};
use loushang::{
    agent::{Exit, Failure, Report},
    ai::Message,
};

fn report(turns: u16, tools: u16, exit: Exit) -> Report {
    Report { turns, tools, exit }
}

#[tokio::test]
async fn stop_during_preparation_sends_nothing() {
    let (mut job, device) = Audit::new();
    let token = job.cancellation();
    let done = job
        .run_with(async {
            device.preparing.notified().await;
            token.cancel();
            device.permit.notify_one();
        })
        .await;
    assert_eq!(done, Ok(report(0, 0, Exit::Failed(Failure::Cancelled))));
    assert_eq!(job.sent(), 0);
    assert_eq!(job.messages().len(), 1);
    assert!(job.dispatched().is_empty());
    assert_eq!(device.snapshot(), [Idle, Idle]);
}

#[tokio::test]
async fn both_results_precede_handoff_and_are_never_mailed() {
    let (mut job, device) = Audit::new();
    device.permit.notify_one();
    let done = job
        .run_with(async {
            device.entered.notified().await;
            assert_eq!(device.confirm(East), Ok(Read(3)));
            assert_eq!(device.stop(East), Ok(Read(3)));
            device.handoff.notify_one();
            device.entered.notified().await;
            assert_eq!(device.confirm(West), Ok(Read(4)));
            device.handoff.notify_one();
        })
        .await;
    assert_eq!(done, Ok(report(2, 2, Exit::Complete)));
    assert_eq!(job.sent(), 2);
    let m = job.messages();
    assert!(matches!(&m[2], Message::Tool{id,content,..} if id=="east" && content=="东库3件"));
    assert!(matches!(&m[3], Message::Tool{id,content,..} if id=="west" && content=="西库4件"));
    assert!(matches!(&m[4],Message::Assistant(a) if a.text=="东库3件，西库4件"));
    assert_eq!(m.len(), 5);
}

#[tokio::test]
async fn targeted_stop_needs_confirmation_and_does_not_stop_the_turn() {
    let (mut job, device) = Audit::new();
    let token = job.cancellation();
    device.permit.notify_one();
    let done = job
        .run_with(async {
            device.yield_both().await;
            device.waiting.notified().await;
            assert_eq!(device.stop(East), Ok(Stopping));
            assert_eq!(device.stop(East), Ok(Stopping));
            assert_eq!(device.snapshot(), [Stopping, Running]);
            assert_eq!(device.confirm(West), Ok(Read(4)));
            device.waiting.notified().await;
            assert_eq!(device.confirm(East), Ok(Stopped));
            assert_eq!(device.confirm(West), Ok(Read(4)));
        })
        .await;
    assert_eq!(done, Ok(report(4, 2, Exit::Complete)));
    assert!(!token.is_cancelled());
    assert_eq!(job.sent(), 4);
    assert_eq!(job.dispatched(), ["east", "west"]);
    let m = job.messages();
    assert!(matches!(&m[2],Message::Tool{id,content,..} if id=="east" && content=="东库已受理"));
    assert!(matches!(&m[3],Message::Tool{id,content,..} if id=="west" && content=="西库已受理"));
    assert_eq!(m[5], Message::User("西库4件".into()));
    assert_eq!(m[7], Message::User("东库已停止".into()));
    assert!(matches!(&m[8],Message::Assistant(a) if a.text=="西库4件，东库已停止"));
    assert_eq!(m.len(), 9);
}

#[tokio::test]
async fn waiting_for_reclamation_is_independent_of_turn_cancellation() {
    let (mut job, device) = Audit::new();
    let token = job.cancellation();
    device.permit.notify_one();
    let done = {
        let run = job.run();
        tokio::pin!(run);
        tokio::select! {
            done = &mut run => panic!("提前返回 {done:?}"),
            () = async {
                device.yield_both().await;
                device.waiting.notified().await;
                token.cancel();
                device.closing.notified().await;
            } => {}
        }
        assert_eq!(device.snapshot(), [Stopping, Stopping]);
        device.confirm(East).unwrap();
        // 主动轮询一次。只核清东库时报告必须仍未就绪。
        tokio::select! {
            biased;
            done = &mut run => panic!("只回收一个库区就返回 {done:?}"),
            () = std::future::ready(()) => {}
        }
        device.confirm(West).unwrap();
        run.await
    };
    let cancelled = report(2, 2, Exit::Failed(Failure::Cancelled));
    assert_eq!(done, Ok(cancelled.clone()));
    assert_eq!(job.proposed_exit(), Some(&cancelled));
    assert_eq!(job.sent(), 2);
    assert_eq!(job.messages().len(), 5);
    assert_eq!(device.snapshot(), [Stopped, Stopped]);
}

#[tokio::test]
async fn an_unconfirmed_stop_stays_with_the_original_executor() {
    let (mut job, device) = Audit::new();
    let token = job.cancellation();
    device.permit.notify_one();
    let done = job
        .run_with(async {
            device.yield_both().await;
            device.waiting.notified().await;
            token.cancel();
            device.closing.notified().await;
            assert_eq!(device.snapshot(), [Stopping, Stopping]);
            device.confirm(West).unwrap();
        })
        .await;
    assert_eq!(done, Ok(report(2, 2, Exit::Failed(Failure::Unresolved))));
    let cancelled = report(2, 2, Exit::Failed(Failure::Cancelled));
    assert_eq!(job.proposed_exit(), Some(&cancelled));
    let m = job.messages().to_vec();
    let (_, other) = Audit::new();
    assert_eq!(other.confirm(East), Err(Failure::Policy));
    assert_eq!(job.reconcile(), Err(Failure::Unresolved));
    assert_eq!(device.snapshot(), [Stopping, Stopped]);
    assert_eq!(job.run().await, Err(Failure::Policy));
    let retry = job.run_with(async { panic!("拒绝重入后不应触发模拟控制") });
    assert_eq!(retry.await, Err(Failure::Policy));
    assert_eq!(device.confirm(East), Ok(Stopped));
    for _ in 0..2 {
        assert_eq!(job.reconcile(), Ok([Stopped, Stopped]));
    }
    assert_eq!(job.proposed_exit(), Some(&cancelled));
    assert_eq!(job.messages(), m);
    assert_eq!(job.sent(), 2);
}

#[tokio::test]
async fn dropping_during_the_first_dispatch_leaves_the_second_unissued() {
    let (mut job, device) = Audit::new();
    device.permit.notify_one();
    tokio::select! {
        done = job.run() => panic!("提前返回 {done:?}"),
        () = device.entered.notified() => {}
    }
    let m = job.messages();
    assert_eq!(m.len(), 2);
    let Message::Assistant(proposal) = &m[1] else {
        panic!()
    };
    assert_eq!(
        proposal
            .calls
            .iter()
            .map(|c| c.id.as_str())
            .collect::<Vec<_>>(),
        ["east", "west"]
    );
    assert_eq!(job.dispatched(), ["east"]);
    assert_eq!(job.proposed_exit(), None);
    assert_eq!(device.snapshot(), [Running, Idle]);
    assert_eq!(job.reconcile(), Err(Failure::Unresolved));
    assert_eq!(device.snapshot(), [Stopping, Idle]);
    assert_eq!(device.stop(West), Err(Failure::Policy));
    device.confirm(East).unwrap();
    assert_eq!(job.reconcile(), Ok([Stopped, Idle]));
    assert_eq!(job.run().await, Err(Failure::Policy));
    assert_eq!(job.sent(), 1);
    assert_eq!(job.messages().len(), 2);
}

#[tokio::test]
async fn an_early_stopped_result_and_a_late_read_use_different_channels() {
    let (mut job, device) = Audit::new();
    device.permit.notify_one();
    let done = job
        .run_with(async {
            device.entered.notified().await;
            assert_eq!(device.stop(East), Ok(Stopping));
            assert_eq!(device.confirm(East), Ok(Stopped));
            device.handoff.notify_one();
            device.entered.notified().await;
            device.handoff.notify_one();
            device.waiting.notified().await;
            assert_eq!(device.confirm(West), Ok(Read(4)));
            assert_eq!(device.confirm(West), Ok(Read(4)));
        })
        .await;
    assert_eq!(done, Ok(report(3, 2, Exit::Complete)));
    assert_eq!(job.sent(), 3);
    assert_eq!(job.dispatched(), ["east", "west"]);
    let m = job.messages();
    assert_eq!(m.len(), 7);
    assert!(matches!(&m[2], Message::Tool { id, content, failed: true }
        if id == "east" && content == "东库已停止"));
    assert!(matches!(&m[3], Message::Tool { id, content, failed: false }
        if id == "west" && content == "西库已受理"));
    assert!(matches!(&m[4], Message::Assistant(a) if a.text == "东库已停止"));
    assert_eq!(m[5], Message::User("西库4件".into()));
    assert!(matches!(&m[6], Message::Assistant(a) if a.text == "东库已停止，西库4件"));
}

#[tokio::test]
async fn abort_after_the_first_dispatch_ends_the_handshake() {
    let (mut job, device) = Audit::new();
    let token = job.cancellation();
    device.permit.notify_one();
    let run = job.run_with(async {
        device.entered.notified().await;
        assert_eq!(device.confirm(East), Ok(Read(3)));
        token.cancel();
        device.handoff.notify_one();
        device.entered.notified().await;
        panic!("撤回后不应派发第二项");
    });
    let done = tokio::time::timeout(std::time::Duration::from_secs(2), run).await;
    assert_eq!(done, Ok(Ok(report(1, 1, Exit::Failed(Failure::Cancelled)))));
    assert_eq!(job.dispatched(), ["east"]);
    assert_eq!(job.reconcile(), Ok([Read(3), Idle]));
    assert_eq!(job.messages().len(), 3);
    assert!(
        matches!(&job.messages()[2], Message::Tool { id, content, failed: false }
        if id == "east" && content == "东库3件")
    );
}

#[tokio::test]
async fn losing_the_controller_cannot_prove_cleanup() {
    let (mut job, device) = Audit::new();
    let token = job.cancellation();
    device.permit.notify_one();
    let done = job
        .run_with(async move {
            device.yield_both().await;
            device.waiting.notified().await;
            drop(device);
            token.cancel();
        })
        .await;
    assert_eq!(done, Ok(report(2, 2, Exit::Failed(Failure::Unresolved))));
    assert_eq!(
        job.proposed_exit(),
        Some(&report(2, 2, Exit::Failed(Failure::Cancelled)))
    );
    assert_eq!(job.reconcile(), Err(Failure::Unresolved));
    assert_eq!(job.run().await, Err(Failure::Policy));
    assert_eq!(job.sent(), 2);
    assert_eq!(job.messages().len(), 5);
}
