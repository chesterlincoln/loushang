use Request::{Check, Revise};
use desk::roles::{Desk, Edition, Next, Refusal, Request, Reviewer};
use loushang::{
    agent::{Exit, Failure, Limits, Report},
    ai::{CallError, Cancellation},
};

const PRIVATE: &str = "内部联络人甲，切勿转发";

fn draft(hour: u8) -> Request {
    Request::Draft {
        hour,
        private: PRIVATE.into(),
    }
}

fn limits(turns: u16, tools: u16) -> Limits {
    Limits { turns, tools }
}
fn first(hour: u8) -> Option<Edition> {
    Some(Edition { version: 1, hour })
}

async fn completed(desk: &mut Desk, r: Request, next: Next) {
    let result = desk.submit(r, Cancellation::new()).await;
    assert_eq!(
        result,
        Ok(Report {
            exit: Exit::Complete,
            turns: 2,
            tools: 1
        })
    );
    assert_eq!(desk.next_step(), next);
}

#[tokio::test]
async fn private_history_stays_with_its_owner_and_one_balance_funds_all_roles() {
    let mut desk = Desk::new(limits(6, 3), Reviewer::Normal);
    completed(&mut desk, draft(8), Next::Check).await;
    assert_eq!(desk.saved(), first(8));
    assert_eq!(desk.remaining(), Some(limits(4, 2)));
    completed(&mut desk, Check(1), Next::Revise).await;
    assert_eq!(desk.saved(), first(8));
    assert_eq!(desk.schedule(), first(10));
    assert_eq!(desk.remaining(), Some(limits(2, 1)));
    completed(&mut desk, Revise(1), Next::Finished).await;
    assert_eq!(
        desk.saved(),
        Some(Edition {
            version: 2,
            hour: 10
        })
    );
    assert_eq!(desk.remaining(), Some(limits(0, 0)));
    assert_eq!(desk.activity(), [(4, 4), (2, 2)]);
}

async fn refused(desk: &mut Desk, r: Request, why: Refusal) {
    let state = |d: &Desk| {
        (
            d.next_step(),
            d.remaining(),
            d.saved(),
            d.schedule(),
            d.activity(),
        )
    };
    let prior = state(desk);
    assert_eq!(desk.submit(r, Cancellation::new()).await, Err(why));
    assert_eq!(state(desk), prior);
}

#[tokio::test]
async fn reject_wrong_version_in_both_directions_before_start_and_allow_exact_retry() {
    let mut desk = Desk::new(limits(9, 9), Reviewer::Normal);
    refused(&mut desk, draft(24), Refusal::InvalidHour).await;
    refused(&mut desk, Check(1), Refusal::Order).await;
    completed(&mut desk, draft(23), Next::Check).await;
    refused(&mut desk, Check(2), Refusal::Version).await;
    completed(&mut desk, Check(1), Next::Revise).await;
    refused(&mut desk, Check(1), Refusal::Order).await;
    refused(&mut desk, Revise(0), Refusal::Version).await;
    completed(&mut desk, Revise(1), Next::Finished).await;
    refused(&mut desk, Revise(1), Refusal::Order).await;
    assert_eq!(desk.remaining(), Some(limits(3, 6)));
}

#[tokio::test]
async fn matching_schedule_needs_no_revision() {
    let mut desk = Desk::new(limits(6, 3), Reviewer::Normal);
    completed(&mut desk, draft(10), Next::Check).await;
    completed(&mut desk, Check(1), Next::Finished).await;
    refused(&mut desk, Revise(1), Refusal::Order).await;
    assert_eq!(desk.saved(), first(10));
}

#[tokio::test]
async fn reader_cannot_write_or_substitute_prose_for_a_checked_result() {
    for (reviewer, exit) in [
        (
            Reviewer::TryWrite,
            Exit::Failed(Failure::Model(CallError::Protocol)),
        ),
        (Reviewer::TextOnly, Exit::Complete),
    ] {
        let mut desk = Desk::new(limits(6, 3), reviewer);
        completed(&mut desk, draft(8), Next::Check).await;
        let report = desk.submit(Check(1), Cancellation::new()).await;
        assert_eq!(
            report,
            Ok(Report {
                turns: 1,
                tools: 0,
                exit
            })
        );
        assert_eq!(desk.remaining(), Some(limits(3, 2)));
        assert_eq!(desk.saved(), first(8));
        assert_eq!(desk.schedule(), None);
        assert_eq!(desk.next_step(), Next::Blocked);
        refused(&mut desk, Revise(1), Refusal::Order).await;
    }
}

#[tokio::test]
async fn either_empty_counter_stops_before_transfer() {
    for budget in [limits(2, 3), limits(6, 1)] {
        let mut desk = Desk::new(budget, Reviewer::Normal);
        completed(&mut desk, draft(9), Next::Check).await;
        refused(&mut desk, Check(1), Refusal::Exhausted).await;
        assert_eq!(desk.activity()[1], (0, 0));
    }
}

#[tokio::test]
async fn a_receipt_without_a_final_answer_never_authorizes_return() {
    let mut desk = Desk::new(limits(3, 3), Reviewer::Normal);
    completed(&mut desk, draft(8), Next::Check).await;
    let report = desk.submit(Check(1), Cancellation::new()).await;
    assert_eq!(
        report,
        Ok(Report {
            turns: 1,
            tools: 1,
            exit: Exit::Budget
        })
    );
    assert_eq!(desk.remaining(), Some(limits(0, 1)));
    assert_eq!(desk.schedule(), first(10));
    assert_eq!(desk.next_step(), Next::Blocked);
    refused(&mut desk, Revise(1), Refusal::Order).await;
}

#[tokio::test]
async fn cancellation_is_settled_before_handoff() {
    let mut desk = Desk::new(limits(6, 3), Reviewer::Normal);
    let cancel = Cancellation::new();
    cancel.cancel();
    assert_eq!(
        desk.submit(draft(8), cancel).await,
        Ok(Report {
            turns: 0,
            tools: 0,
            exit: Exit::Failed(Failure::Cancelled)
        })
    );
    assert_eq!(desk.remaining(), Some(limits(6, 3)));
    refused(&mut desk, Check(1), Refusal::Order).await;
    assert_eq!(desk.activity(), [(0, 0), (0, 0)]);
}

#[tokio::test]
async fn private_input_is_bounded_before_transfer() {
    let mut desk = Desk::new(limits(6, 3), Reviewer::Normal);
    let with_note = |private| Request::Draft { hour: 8, private };
    let note = "甲".repeat(341);
    for bad in ["  ".into(), format!("{note}ab")] {
        refused(&mut desk, with_note(bad), Refusal::PrivateInput).await;
    }
    completed(&mut desk, with_note(format!("{note}a")), Next::Check).await;
}
