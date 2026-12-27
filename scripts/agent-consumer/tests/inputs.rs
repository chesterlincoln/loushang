use desk::shift;

use loushang::{
    agent::{self, Exit, Failure, InputKind::*, Report},
    ai::{Cancellation, Message},
};
use shift::{Desk, Gate, Item::*, LIMIT, Stage::*};

#[tokio::test]
async fn withdraw_while_first_read_is_pending_and_observe_both_results_before_delivery() {
    let gate = Gate::default();
    let mut host = Desk::new(&gate);
    let (report, ()) = tokio::join!(agent::run(&mut host, LIMIT, Cancellation::new()), async {
        gate.entered.notified().await;
        let mut inbox = gate.inbox.lock().unwrap();
        for item in [Next, Old, Unit, Notice] {
            assert_eq!(inbox.offer(item), Ok(Queued));
        }
        assert!(!inbox.withdraw(Notice));
        assert!(inbox.withdraw(Old));
        assert!(!inbox.withdraw(Old));
        assert_eq!(inbox.offer(Old), Ok(Withdrawn));
        assert_eq!(inbox.offer(Unit), Ok(Queued));
        gate.release.notify_one();
    });
    assert_eq!(
        report,
        Report {
            turns: 3,
            tools: 2,
            exit: Exit::Complete
        }
    );
    assert_eq!(host.reads, 2);
    assert_eq!(
        host.polls,
        [Mailbox, Mailbox, Steering, Mailbox, Steering, FollowUp]
    );
    let m = &host.log.messages;
    assert_eq!(m.len(), 9);
    assert!(matches!(&m[2], Message::Tool { id, content, .. } if id=="east" && content=="3"));
    assert!(matches!(&m[3], Message::Tool { id, content, .. } if id=="west" && content=="4"));
    assert_eq!(
        m[4..6],
        [
            Message::User("已复核".into()),
            Message::User("注明单位".into())
        ]
    );
    assert!(matches!(&m[6], Message::Assistant(a) if a.text=="已复核，共7件"));
    assert_eq!(m[7], Message::User("生成标题".into()));
    assert!(matches!(&m[8], Message::Assistant(a) if a.text=="库存日报"));
    let mut inbox = gate.inbox.lock().unwrap();
    for item in [Notice, Unit, Next] {
        assert!(!inbox.withdraw(item));
        assert_eq!(inbox.offer(item), Ok(Committed));
    }
}

#[tokio::test]
async fn cancel_with_an_unpaired_proposal_keeps_the_queue_editable() {
    let gate = Gate::default();
    let mut host = Desk::new(&gate);
    let cancel = Cancellation::new();
    let (report, ()) = tokio::join!(agent::run(&mut host, LIMIT, cancel.clone()), async {
        gate.entered.notified().await;
        let mut inbox = gate.inbox.lock().unwrap();
        inbox.offer(Unit).unwrap();
        inbox.offer(Next).unwrap();
        cancel.cancel();
    });
    assert_eq!(
        report,
        Report {
            turns: 1,
            tools: 1,
            exit: Exit::Failed(Failure::Cancelled)
        }
    );
    assert_eq!(host.log.messages.len(), 2);
    assert_eq!(host.reads, 0);
    assert_eq!(host.polls, [Mailbox]);
    let mut inbox = gate.inbox.lock().unwrap();
    assert!(inbox.withdraw(Next));
    assert_eq!(inbox.offer(Unit), Ok(Queued));
}

#[tokio::test]
async fn late_steering_blocks_switch_until_reconciled() {
    use loushang::agent::Host;
    let gate = Gate::default();
    let mut host = Desk::new(&gate);
    let token = Cancellation::new();
    gate.release.notify_one();
    assert_eq!(
        agent::run(&mut host, LIMIT, token.clone()).await.exit,
        Exit::Complete
    );
    gate.inbox.lock().unwrap().offer(Next).unwrap();
    assert!(!host.accept_input(Steering, &token).await.unwrap());
    gate.inbox.lock().unwrap().offer(Old).unwrap();
    assert_eq!(
        host.accept_input(FollowUp, &token).await,
        Err(Failure::Policy)
    );
    assert_eq!(host.log.messages.len(), 5);
    assert!(gate.inbox.lock().unwrap().withdraw(Old));
    assert!(host.accept_input(FollowUp, &token).await.unwrap());
    assert_eq!(gate.inbox.lock().unwrap().offer(Unit), Err(Failure::Policy));
    assert_eq!(host.log.messages.len(), 6);
}

#[tokio::test]
async fn a_notice_before_the_first_sample_does_not_shift_the_proposal() {
    let gate = Gate::default();
    let mut host = Desk::new(&gate);
    {
        let mut inbox = gate.inbox.lock().unwrap();
        inbox.offer(Unit).unwrap();
        inbox.offer(Notice).unwrap();
    }
    gate.release.notify_one();
    let report = agent::run(&mut host, LIMIT, Cancellation::new()).await;
    assert_eq!(
        report,
        Report {
            turns: 2,
            tools: 2,
            exit: Exit::Complete
        }
    );
    assert_eq!(host.reads, 2);
    let m = &host.log.messages;
    assert_eq!(m[1], Message::User("已复核".into()));
    assert!(matches!(&m[2],Message::Assistant(query) if query.calls.len()==2));
    assert!(matches!(&m[3],Message::Tool{id,..} if id=="east"));
    assert!(matches!(&m[4],Message::Tool{id,..} if id=="west"));
    assert_eq!(m[5], Message::User("注明单位".into()));
    assert!(matches!(&m[6],Message::Assistant(answer) if answer.text=="已复核，共7件"));
    assert_eq!(m.len(), 7);
}

#[tokio::test]
async fn corrections_across_replies_use_the_original_readings_in_either_order() {
    use loushang::agent::Limits;

    for (first, late, initial, late_text) in [
        (Unit, Notice, "共7件", "已复核"),
        (Notice, Unit, "已复核，共7件", "注明单位"),
    ] {
        let gate = Gate::default();
        let mut host = Desk::new(&gate);
        let lookup = Limits { turns: 2, tools: 2 };
        let (report, ()) =
            tokio::join!(agent::run(&mut host, lookup, Cancellation::new()), async {
                gate.entered.notified().await;
                assert_eq!(gate.inbox.lock().unwrap().offer(first), Ok(Queued));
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
        let original = host.log.messages.clone();
        assert!(
            matches!(&original[2], Message::Tool {id, content, ..} if id=="east" && content=="3")
        );
        assert!(
            matches!(&original[3], Message::Tool {id, content, ..} if id=="west" && content=="4")
        );
        assert!(matches!(original.last(), Some(Message::Assistant(a)) if a.text == initial));
        {
            let mut inbox = gate.inbox.lock().unwrap();
            assert_eq!(inbox.offer(first), Ok(Committed));
            assert_eq!(inbox.offer(Next), Ok(Queued));
            assert_eq!(inbox.offer(late), Ok(Queued));
        }

        let rest = Limits { turns: 1, tools: 0 };
        let report = agent::continue_after_reply(&mut host, rest, Cancellation::new()).await;
        let mut inbox = gate.inbox.lock().unwrap();
        assert_eq!(inbox.offer(late), Ok(Committed));
        assert_eq!(inbox.offer(first), Ok(Committed));
        assert_eq!(inbox.offer(Next), Ok(Queued));
        assert_eq!(
            report,
            Report {
                turns: 1,
                tools: 0,
                exit: Exit::Complete
            }
        );
        assert_eq!(host.reads, 2);
        let (old, new) = host.log.messages.split_at(original.len());
        assert_eq!(old, original);
        assert_eq!(new.len(), 2);
        assert_eq!(new[0], Message::User(late_text.into()));
        assert!(matches!(&new[1], Message::Assistant(a) if a.text == "已复核，共7件"));
    }
}
