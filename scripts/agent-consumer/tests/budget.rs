use desk::budget::{Plan::*, Ticket};
use loushang::agent::{Exit::*, Failure, Limits, Report};

fn limits(turns: u16, tools: u16) -> Limits {
    Limits { turns, tools }
}

#[tokio::test]
async fn over_budget_rejects_the_whole_batch() {
    let mut t = Ticket::new(limits(3, 2));
    assert_eq!(
        t.drive(3, Normal).await,
        Ok(Report {
            turns: 1,
            tools: 0,
            exit: Budget
        })
    );
    assert_eq!(t.remaining(), Some(limits(2, 2)));
    assert_eq!(t.commits(), 0);
    assert!(t.proposed().is_empty());
    assert!(t.dispatched().is_empty());
    assert!(t.executed().is_empty());
    assert_eq!(t.polls(), 1);
}

#[tokio::test]
async fn lost_receipt_blocks_sampling_until_checked() {
    let mut t = Ticket::new(limits(2, 3));
    assert_eq!(
        t.drive(2, Lost).await,
        Ok(Report {
            turns: 1,
            tools: 2,
            exit: Failed(Failure::Unresolved)
        })
    );
    assert_eq!(t.remaining(), Some(limits(1, 1)));
    assert_eq!(t.proposed(), ["paper", "ink", "pen"]);
    assert_eq!(t.dispatched(), ["paper", "ink"]);
    assert_eq!(t.receipts(), [("paper", "纸有货", false)]);
    assert_eq!(t.drive(1, Normal).await, Err(Failure::Unresolved));
    assert_eq!(t.polls(), 1);
    assert_eq!(t.remaining(), Some(limits(1, 1)));
    t.reconcile().unwrap();
    t.reconcile().unwrap();
    assert_eq!(
        t.receipts(),
        [
            ("paper", "纸有货", false),
            ("ink", "墨缺货", false),
            ("pen", "笔未查", true)
        ]
    );
    assert_eq!(t.drive(2, Normal).await.unwrap().exit, Complete);
    assert_eq!(t.answer(), Some("纸有货，墨缺货，笔未查"));
    assert_eq!(t.executed(), ["paper", "ink"]);
    assert_eq!(t.remaining(), Some(limits(0, 1)));
}

#[tokio::test]
async fn refusal_counts_as_dispatch_and_zero_tools_allows_a_reply() {
    let mut t = Ticket::new(limits(3, 3));
    assert_eq!(
        t.drive(1, Refused).await,
        Ok(Report {
            turns: 1,
            tools: 3,
            exit: Budget
        })
    );
    assert_eq!(t.dispatched(), ["paper", "ink", "pen"]);
    assert_eq!(t.executed(), ["paper", "pen"]);
    assert_eq!(
        t.receipts(),
        [
            ("paper", "纸有货", false),
            ("ink", "墨拒查", true),
            ("pen", "笔有货", false)
        ]
    );
    assert_eq!(t.remaining(), Some(limits(2, 0)));
    assert_eq!(t.polls(), 1);
    assert_eq!(t.drive(2, Replay("paper")).await.unwrap().exit, Budget);
    assert_eq!(t.commits(), 1);
    assert_eq!(t.remaining(), Some(limits(1, 0)));
    assert_eq!(t.polls(), 2);
    assert_eq!(t.drive(2, Normal).await.unwrap().exit, Complete);
    assert_eq!(t.answer(), Some("纸有货，墨拒查，笔有货"));
    assert_eq!(t.remaining(), Some(limits(0, 0)));
    assert_eq!(t.drive(2, Normal).await.unwrap().exit, Budget);
    assert_eq!(t.polls(), 3);
}

#[tokio::test]
async fn hidden_id_rejects_even_the_fresh_prefix() {
    for id in ["paper", "ink", "pen"] {
        let mut t = Ticket::new(limits(3, 4));
        assert_eq!(
            t.drive(1, Lost).await.unwrap().exit,
            Failed(Failure::Unresolved)
        );
        t.reconcile().unwrap();
        assert_eq!(
            t.drive(2, Replay(id)).await,
            Ok(Report {
                turns: 1,
                tools: 0,
                exit: Failed(Failure::Duplicate)
            })
        );
        assert_eq!(t.commits(), 2);
        assert_eq!(t.proposed(), ["paper", "ink", "pen"]);
        assert_eq!(t.remaining(), Some(limits(1, 2)));
        assert_eq!(t.drive(1, Normal).await.unwrap().exit, Complete);
        assert_eq!(t.executed(), ["paper", "ink"]);
        assert_eq!(t.dispatched(), ["paper", "ink"]);
    }
}

#[tokio::test]
async fn same_batch_duplicate_and_cancellation_have_different_costs() {
    let mut t = Ticket::new(limits(2, 4));
    assert_eq!(
        t.drive(2, Replay("fresh")).await.unwrap().exit,
        Failed(Failure::Model(loushang::ai::CallError::Protocol))
    );
    assert_eq!(t.commits(), 0);
    assert_eq!(
        t.drive(2, Cancel).await.unwrap().exit,
        Failed(Failure::Cancelled)
    );
    assert_eq!(t.dispatched(), ["paper"]);
    assert_eq!(t.receipts(), [("paper", "纸有货", false)]);
    assert_eq!(t.remaining(), Some(limits(0, 3)));
    assert_eq!(t.reconcile(), Err(Failure::Unresolved));
    assert_eq!(t.drive(1, Normal).await, Err(Failure::Unresolved));
    assert_eq!(t.polls(), 2);
}

#[tokio::test]
async fn zero_turns_polls_nothing() {
    let mut t = Ticket::new(limits(0, u16::MAX));
    assert_eq!(
        t.drive(1, Normal).await,
        Ok(Report {
            turns: 0,
            tools: 0,
            exit: Budget
        })
    );
    assert_eq!(t.polls(), 0);
    assert_eq!(t.commits(), 0);
}

#[tokio::test]
async fn exact_fit_completes_in_one_drive() {
    let mut t = Ticket::new(limits(2, 3));
    assert_eq!(
        t.drive(2, Normal).await,
        Ok(Report {
            turns: 2,
            tools: 3,
            exit: Complete
        })
    );
    assert_eq!(t.remaining(), Some(limits(0, 0)));
    assert_eq!(t.answer(), Some("纸有货，墨缺货，笔有货"));
    assert_eq!(t.dispatched(), ["paper", "ink", "pen"]);
    assert_eq!(t.executed(), ["paper", "ink", "pen"]);
}

#[tokio::test]
async fn dropping_a_started_drive_leaves_no_spendable_balance() {
    let mut ticket = Ticket::new(limits(3, 3));
    // 单线程运行时只轮询到首次等待。模型任务尚未返回，没有可用于结算的报告。
    tokio::select! {
        biased;
        result = ticket.drive(2, Normal) => panic!("未等到挂起点 {result:?}"),
        () = std::future::ready(()) => {}
    }
    assert_eq!(ticket.polls(), 1);
    assert_eq!(ticket.remaining(), None);
    assert!(ticket.proposed().is_empty());
    assert_eq!(ticket.drive(1, Normal).await, Err(Failure::Unresolved));
    assert_eq!(ticket.polls(), 1);
    assert!(ticket.dispatched().is_empty());
    assert!(ticket.executed().is_empty());
}
