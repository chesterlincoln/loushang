use desk::shift;

use loushang::{
    agent::{self, Control, EntryPoint, Exit, Failure, Phase::*, Report},
    ai::{Cancellation, Stop},
};
use shift::{Desk, Gate, LIMIT};

#[tokio::test]
async fn recover_a_slow_cursor_without_rolling_back_the_display() {
    let gate = Gate::default();
    let mut host = Desk::new(&gate);
    host.detail = shift::Detail::Answer;
    let (run, mut slow) = agent::observe(&mut host, LIMIT, Cancellation::new(), EntryPoint::Run);
    assert_eq!(slow.next().await.unwrap().phase, Ready);
    let mut early = slow.clone();
    let (report, ()) = tokio::join!(run, async {
        gate.entered.notified().await;
        assert_eq!(early.snapshot().phase, ToolDispatched);
        let mut phases = vec![];
        while phases.last() != Some(&ToolDispatched) {
            phases.push(early.next().await.unwrap().phase);
        }
        assert_eq!(phases[0..3], [Started, Preparing, Sampling]);
        assert!(phases[3..].starts_with(&[Preview]));
        assert!(phases.ends_with(&[ReplyCommitted(Stop::ToolUse), ToolDispatched]));
        gate.release.notify_one();
    });
    assert_eq!(
        report,
        Report {
            turns: 2,
            tools: 2,
            exit: Exit::Complete
        }
    );
    let end = slow.snapshot();
    let mut replay = slow.clone();
    let first = replay.next().await.unwrap();
    assert!(first.sequence > 1);
    assert_eq!(first.sequence, end.sequence - 63);
    for seq in first.sequence + 1..=end.sequence {
        let event = replay.next().await.unwrap();
        assert_eq!(event.sequence, seq);
        if seq == end.sequence - 1 {
            assert_eq!(event.phase, ReplyCommitted(Stop::Complete));
        }
    }
    assert!(replay.next().await.is_none());
    let mut view = shift::Screen::default();
    assert_eq!(view.advance(&mut slow).await, Some(end.clone()));
    assert_eq!(view.missing, first.sequence - 1);
    assert_eq!(end.phase, Finished(Exit::Complete));
    assert_eq!((end.turns, end.tools), (2, 2));
    assert_eq!(view.advance(&mut slow).await, None);
    assert_eq!(host.reads, 2);
}

#[tokio::test]
async fn disconnecting_every_reader_does_not_stop_the_driver() {
    for keep in [true, false] {
        let gate = Gate::default();
        let mut host = Desk::new(&gate);
        let (run, monitor) = agent::observe(&mut host, LIMIT, Cancellation::new(), EntryPoint::Run);
        let mut observer = Some(monitor);
        let (report, ()) = tokio::join!(run, async {
            gate.entered.notified().await;
            if !keep {
                drop(observer.take());
            }
            gate.release.notify_one();
        });
        assert_eq!(
            report,
            Report {
                turns: 2,
                tools: 2,
                exit: Exit::Complete
            }
        );
        assert_eq!(host.reads, 2);
        assert_eq!(host.log.messages.len(), 5);
        if let Some(mut reader) = observer {
            let mut tools = vec![];
            while let Some(event) = reader.next().await {
                if matches!(event.phase, ToolDispatched | ToolReturned(_)) {
                    tools.push(event.phase);
                }
            }
            assert_eq!(
                tools,
                [
                    ToolDispatched,
                    ToolReturned(Ok(Control::Continue)),
                    ToolDispatched,
                    ToolReturned(Ok(Control::Continue))
                ]
            );
        }
    }
}

#[tokio::test]
async fn dropping_the_driver_is_different_from_cancelling_and_waiting() {
    for abandon in [true, false] {
        let gate = Gate::default();
        let mut host = Desk::new(&gate);
        let cancel = Cancellation::new();
        let (run, mut reader) = agent::observe(&mut host, LIMIT, cancel.clone(), EntryPoint::Run);
        let mut run = Box::pin(run);
        tokio::select! {
            _ = gate.entered.notified() => {}
            _ = &mut run => panic!("工具仍在等待"),
        }
        let expected = if abandon {
            drop(run);
            vec![Abandoned]
        } else {
            cancel.cancel();
            let report = run.await;
            assert_eq!(report.exit, Exit::Failed(Failure::Cancelled));
            vec![ToolReturned(Err(Failure::Cancelled)), Finished(report.exit)]
        };
        while reader.next().await.unwrap().phase != ToolDispatched {}
        for phase in expected {
            assert_eq!(reader.next().await.unwrap().phase, phase);
        }
        assert!(reader.next().await.is_none());
        assert_eq!((host.reads, host.log.messages.len()), (0, 2));
    }
}

#[tokio::test]
async fn live_events_resume_after_refresh_without_replaying_older_previews() {
    let gate = Gate::default();
    let mut host = Desk::new(&gate);
    host.detail = shift::Detail::Proposal;
    let (run, mut monitor) = agent::observe(&mut host, LIMIT, Cancellation::new(), EntryPoint::Run);
    assert_eq!(monitor.next().await.unwrap().phase, Ready);
    let mut screen = shift::Screen::default();
    let (report, refreshed) = tokio::join!(run, async {
        gate.entered.notified().await;
        let snapshot = monitor.snapshot();
        assert_eq!(snapshot.phase, ToolDispatched);
        assert_eq!(screen.advance(&mut monitor).await, Some(snapshot.clone()));
        assert!(screen.missing > 0);
        gate.release.notify_one();
        snapshot.sequence
    });
    assert_eq!(report.exit, Exit::Complete);
    let first = screen.advance(&mut monitor).await.unwrap();
    assert_eq!(first.sequence, refreshed + 1);
    assert_eq!(first.phase, ToolReturned(Ok(Control::Continue)));
    let mut last = first;
    while let Some(next) = screen.advance(&mut monitor).await {
        assert_eq!(next.sequence, last.sequence + 1);
        last = next;
    }
    assert_eq!(last.phase, Finished(Exit::Complete));
    assert_eq!(screen.missing, refreshed - 64);
}
