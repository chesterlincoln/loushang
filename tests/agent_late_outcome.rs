#![forbid(unsafe_code)]
#[path = "../examples/agent_late_outcome/host.rs"]
mod host;
use host::{Desk, Equipment, Reading};
use loushang::{agent::*, ai::*};
use std::{io::ErrorKind, time::Duration};
use tokio::{sync::oneshot::Sender, time::timeout};

fn report(error: Failure) -> Report {
    Report {
        turns: 1,
        tools: 1,
        exit: Exit::Failed(error),
    }
}
fn history(d: &Desk, wrote: bool) {
    let m = d.history();
    assert_eq!(m.len(), 2 + usize::from(wrote));
    assert!(matches!(&m[0],Message::User(t) if t=="count"));
    assert!(matches!(&m[1],Message::Assistant(r) if r.calls.len()==1 && r.calls[0].id=="slot"));
    if wrote {
        assert!(
            matches!(&m[2],Message::Tool{id,content,failed:false} if id=="slot"&&content=="running")
        );
    }
    assert_eq!(d.counts(), (1, 1, 1));
}
async fn withdraw(
    d: &mut Desk,
    e: Equipment,
    write: Result<(), Failure>,
    result: Option<Reading>,
) -> (Report, Option<Sender<Reading>>, Cancellation) {
    let stop = Cancellation::new();
    let (work, mut monitor) = observe(
        d,
        Limits { turns: 3, tools: 2 },
        stop.clone(),
        EntryPoint::Run,
    );
    let receipt = write.clone().map(|()| Control::Continue);
    let operator = async {
        let (token, terminal) = e.started.await.unwrap();
        assert!(!token.is_cancelled());
        stop.cancel();
        assert!(token.is_cancelled());
        e.write.send(write).unwrap();
        e.settling.await.unwrap();
        if let Some(value) = result {
            terminal.send(value).unwrap();
            None
        } else {
            e.deadline.send(()).unwrap();
            Some(terminal)
        }
    };
    let (actual, late) = timeout(Duration::from_secs(8), async {
        tokio::join!(work, operator)
    })
    .await
    .unwrap();
    let mut phases = vec![];
    let mut preview = false;
    while let Some(p) = monitor.next().await {
        if p.phase != Phase::Preview {
            phases.push(p.phase);
        } else {
            preview = true;
        }
    }
    assert_eq!(
        preview,
        std::env::var("SCAN_MODE").as_deref() != Ok("plain")
    );
    assert_eq!(
        phases,
        [
            Phase::Ready,
            Phase::Started,
            Phase::Preparing,
            Phase::Sampling,
            Phase::ReplyCommitted(Stop::ToolUse),
            Phase::ToolDispatched,
            Phase::ToolReturned(receipt),
            Phase::Settling,
            Phase::Finished(actual.exit.clone())
        ]
    );
    (actual, late, stop)
}
#[tokio::test]
async fn late_after_deadline_stays_with_original_owner() {
    let (mut old, a) = Desk::open();
    let (first, ticket, _) = withdraw(&mut old, a, Ok(()), None).await;
    assert_eq!(first, report(Failure::Unresolved));
    assert_eq!(old.proposal(), Some(&report(Failure::Cancelled)));
    assert_eq!(old.reconcile(), Err(Failure::Unresolved));
    assert!(old.pending_work().is_some());
    let (mut next, b) = Desk::open();
    let (second, other, _) = withdraw(&mut next, b, Ok(()), None).await;
    assert_eq!(second, first);
    ticket.unwrap().send(Ok(37)).unwrap();
    assert_eq!(next.reconcile(), Err(Failure::Unresolved));
    assert_eq!(old.reconcile(), Ok(Ok(37)));
    assert!(old.pending_work().is_none());
    other.unwrap().send(Err(ErrorKind::Interrupted)).unwrap();
    assert_eq!(next.reconcile(), Ok(Err(ErrorKind::Interrupted)));
    for _ in 0..2 {
        assert_eq!(old.reconcile(), Ok(Ok(37)));
        assert_eq!(old.proposal(), Some(&report(Failure::Cancelled)));
        history(&old, true);
        history(&next, true);
    }
}
#[tokio::test]
async fn cancellation_cannot_hide_a_write_failure() {
    for result in [Some(Ok(52)), None] {
        let (mut desk, e) = Desk::open();
        let (r, late, _) = withdraw(&mut desk, e, Err(Failure::Storage), result).await;
        assert_eq!(desk.proposal(), Some(&report(Failure::Storage)));
        if let Some(t) = late {
            assert_eq!(r, report(Failure::Unresolved));
            assert_eq!(desk.reconcile(), Err(Failure::Unresolved));
            t.send(Ok(52)).unwrap();
        } else {
            assert_eq!(r, report(Failure::Storage));
        }
        assert_eq!(desk.reconcile(), Ok(Ok(52)));
        history(&desk, false);
    }
}
#[tokio::test]
async fn stopped_turn_is_closed_to_resampling() {
    for value in [Ok(11), Err(ErrorKind::PermissionDenied)] {
        let (mut d, e) = Desk::open();
        let (actual, _, stop) = withdraw(&mut d, e, Ok(()), Some(value)).await;
        assert_eq!(actual, report(Failure::Cancelled));
        assert!(d.pending_work().is_none());
        assert_eq!(d.reconcile(), Ok(value));
        repeat(&mut d, stop, Some(value)).await;
        assert_eq!(d.proposal(), Some(&actual));
        history(&d, true);
    }
}
#[tokio::test]
async fn closed_port_cannot_certify_cleanup() {
    let (mut d, e) = Desk::open();
    let (_, late, stop) = withdraw(&mut d, e, Ok(()), None).await;
    drop(late);
    assert_eq!(d.reconcile(), Err(Failure::Unresolved));
    assert!(d.pending_work().is_some());
    repeat(&mut d, stop, None).await;
    assert_eq!(d.proposal(), Some(&report(Failure::Cancelled)));
    history(&d, true);
}
#[tokio::test]
async fn already_exited_is_preserved_at_settlement() {
    let (mut d, e) = Desk::open();
    let stop = Cancellation::new();
    let (work, monitor) = observe(&mut d, Limits::default(), stop.clone(), EntryPoint::Run);
    let operator = async {
        let (token, terminal) = e.started.await.unwrap();
        terminal.send(Ok(8)).unwrap();
        stop.cancel();
        assert!(token.is_cancelled());
        e.deadline.send(()).unwrap();
        e.write.send(Ok(())).unwrap();
        e.settling.await.unwrap();
    };
    let (r, ()) = timeout(Duration::from_secs(8), async {
        tokio::join!(work, operator)
    })
    .await
    .unwrap();
    assert_eq!(r, report(Failure::Cancelled));
    assert_eq!(monitor.snapshot().phase, Phase::Finished(r.exit.clone()));
    assert_eq!(d.reconcile(), Ok(Ok(8)));
    assert!(d.pending_work().is_none());
    history(&d, true);
}

async fn repeat(d: &mut Desk, cancelled: Cancellation, known: Option<Reading>) {
    let snapshot = d.history().to_vec();
    let proposed = d.proposal().cloned();
    assert!(cancelled.is_cancelled());
    for (turns, token, exit) in [
        (1, Cancellation::new(), Exit::Failed(Failure::Policy)),
        (1, cancelled.clone(), Exit::Failed(Failure::Cancelled)),
        (0, Cancellation::new(), Exit::Budget),
        (0, cancelled, Exit::Budget),
    ] {
        let expected = if known.is_some() {
            exit
        } else {
            Exit::Failed(Failure::Unresolved)
        };
        assert_eq!(
            run(d, Limits { turns, tools: 2 }, token).await,
            Report {
                turns: 0,
                tools: 0,
                exit: expected
            }
        );
        assert_eq!(d.proposal(), proposed.as_ref());
        assert_eq!(d.history(), snapshot);
        assert_eq!(d.counts(), (1, 1, 1));
        assert_eq!(d.reconcile(), known.ok_or(Failure::Unresolved));
        assert_eq!(d.pending_work().is_none(), known.is_some());
    }
}

#[tokio::test]
async fn queued_reading_requires_explicit_reconciliation() {
    let (mut d, e) = Desk::open();
    assert_eq!(d.reconcile(), Err(Failure::Unresolved));
    assert!(d.pending_work().is_none());
    assert_eq!(d.counts(), (0, 0, 0));
    let (first, late, stop) = withdraw(&mut d, e, Ok(()), None).await;
    assert_eq!(first, report(Failure::Unresolved));
    late.unwrap().send(Ok(29)).unwrap();
    assert_eq!(
        run(&mut d, Limits::default(), stop.clone()).await,
        Report {
            turns: 0,
            tools: 0,
            exit: Exit::Failed(Failure::Unresolved)
        }
    );
    assert!(d.pending_work().is_some());
    assert_eq!(d.reconcile(), Ok(Ok(29)));
    repeat(&mut d, stop, Some(Ok(29))).await;
    assert_eq!(d.proposal(), Some(&report(Failure::Cancelled)));
    history(&d, true);
}

#[tokio::test]
async fn lost_start_receiver_does_not_certify_exit() {
    let (mut d, e) = Desk::open();
    drop(e.started);
    let outcome = run(&mut d, Limits::default(), Cancellation::new()).await;
    assert_eq!(outcome, report(Failure::Unresolved));
    assert_eq!(d.proposal(), Some(&outcome));
    assert_eq!(d.reconcile(), Err(Failure::Unresolved));
    assert!(d.pending_work().is_some());
    history(&d, false);
}

#[tokio::test]
async fn dropped_driver_leaves_the_settling_owner_intact() {
    let (mut d, e) = Desk::open();
    let stop = Cancellation::new();
    let ticket = {
        let drive = run(&mut d, Limits::default(), stop.clone());
        let interrupt = async {
            let (child, ticket) = e.started.await.unwrap();
            child.cancel();
            assert!(!stop.is_cancelled());
            stop.cancel();
            e.write.send(Ok(())).unwrap();
            e.settling.await.unwrap();
            ticket
        };
        tokio::select! {
            r = drive => panic!("unexpected report: {r:?}"),
            ticket = interrupt => ticket,
        }
    };
    assert!(d.pending_work().is_some());
    assert_eq!(d.reconcile(), Err(Failure::Unresolved));
    ticket.send(Err(ErrorKind::Interrupted)).unwrap();
    assert_eq!(d.reconcile(), Ok(Err(ErrorKind::Interrupted)));
    assert!(d.pending_work().is_none());
    assert_eq!(d.proposal(), Some(&report(Failure::Cancelled)));
    history(&d, true);
}

#[tokio::test]
async fn missing_write_and_deadline_use_separate_fallbacks() {
    let (mut d, e) = Desk::open();
    let stop = Cancellation::new();
    let drive = run(&mut d, Limits::default(), stop.clone());
    // 持有两个发送端直至报告返回，断线不能冒充超时。
    let guards = (e.write, e.deadline);
    let start = std::time::Instant::now();
    let operator = async {
        let (_, ticket) = e.started.await.unwrap();
        stop.cancel();
        e.settling.await.unwrap();
        (ticket, start.elapsed())
    };
    let (r, (ticket, settling)) = timeout(Duration::from_secs(12), async {
        tokio::join!(drive, operator)
    })
    .await
    .unwrap();
    let elapsed = start.elapsed();
    drop(guards);
    eprintln!("two fallback waits: settling observed at {settling:?}, report at {elapsed:?}");
    assert!(settling >= Duration::from_secs(3));
    assert!(elapsed >= Duration::from_secs(6));
    assert_eq!(r, report(Failure::Unresolved));
    assert_eq!(d.proposal(), Some(&r));
    assert!(d.pending_work().is_some());
    assert_eq!(d.reconcile(), Err(Failure::Unresolved));
    ticket.send(Ok(22)).unwrap();
    assert_eq!(d.reconcile(), Ok(Ok(22)));
    assert!(d.pending_work().is_none());
    history(&d, false);
}

#[tokio::test]
async fn invalid_calls_and_retries_cannot_take_another_slot() {
    let (mut d, e) = Desk::open();
    assert!(!d.invalid_mode());
    let sample = d.prepare(1).await.unwrap();
    let reply = complete(&sample.model, sample.context, sample.options)
        .await
        .unwrap();
    let call = &reply.calls[0];
    let valid = Cancellation::new();
    assert_eq!(d.execute(call, &valid).await, Err(Failure::Policy));
    for (name, id, arguments) in [
        ("erase", "slot", serde_json::json!({})),
        ("scan", "other", serde_json::json!({})),
        ("scan", "slot", serde_json::json!({"write":true})),
    ] {
        let mut bad = reply.clone();
        bad.calls[0] = ToolCall {
            name: name.into(),
            id: id.into(),
            arguments,
        };
        assert_eq!(d.commit(&bad).await, Err(Failure::Policy));
    }
    for calls in [vec![], vec![call.clone(), call.clone()]] {
        let mut bad = reply.clone();
        bad.calls = calls;
        assert_eq!(d.commit(&bad).await, Err(Failure::Policy));
    }
    assert_eq!(d.counts(), (1, 0, 0));
    d.commit(&reply).await.unwrap();
    assert_eq!(d.commit(&reply).await, Err(Failure::Duplicate));
    let cancelled = Cancellation::new();
    cancelled.cancel();
    assert_eq!(d.execute(call, &cancelled).await, Err(Failure::Cancelled));
    let mut altered = call.clone();
    altered.id = "other".into();
    assert_eq!(d.execute(&altered, &valid).await, Err(Failure::Policy));
    assert_eq!(d.counts(), (1, 1, 0));
    assert!(d.pending_work().is_none());

    e.write.send(Err(Failure::Storage)).unwrap();
    assert_eq!(d.execute(call, &valid).await, Err(Failure::Storage));
    assert_eq!(d.execute(call, &valid).await, Err(Failure::Duplicate));
    let (_, ticket) = e.started.await.unwrap();
    ticket.send(Ok(7)).unwrap();
    assert_eq!(d.reconcile(), Ok(Ok(7)));
    assert!(d.pending_work().is_none());
    history(&d, false);
}

#[tokio::test]
async fn disconnected_writer_cannot_be_cleared_by_device_success() {
    let (mut d, e) = Desk::open();
    let stop = Cancellation::new();
    let drive = run(&mut d, Limits::default(), stop.clone());
    let operator = async {
        let (_, ticket) = e.started.await.unwrap();
        stop.cancel();
        drop(e.write);
        e.settling.await.unwrap();
        ticket.send(Ok(16)).unwrap();
    };
    let (r, ()) = timeout(Duration::from_secs(8), async {
        tokio::join!(drive, operator)
    })
    .await
    .unwrap();
    assert_eq!(r, report(Failure::Unresolved));
    assert_eq!(d.proposal(), Some(&r));
    assert_eq!(d.reconcile(), Ok(Ok(16)));
    assert!(d.pending_work().is_none());
    history(&d, false);
}
