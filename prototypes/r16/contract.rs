use Request::{Check, Revise};
use desk::{Desk, Edition, Next, Refusal, Request, Reviewer};
use loushang::{
    agent::{Exit, Failure, Limits, Report},
    ai::{CallError, Cancellation, Context, Message, Tool},
};
use serde_json::json;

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

fn only_tool(context: &Context, name: &str, description: &str) {
    assert_eq!(context.system.as_deref(), Some(description));
    assert_eq!(
        context.tools,
        [Tool {
            name: name.into(),
            description: description.into(),
            parameters: json!({"type":"object","additionalProperties":false})
        }]
    );
}

fn isolated_reader(desk: &Desk) {
    let (contexts, sends) = desk.reader_trace();
    assert_eq!((contexts.len(), sends), (2, 2));
    for context in contexts {
        only_tool(context, "hours", "只读核对周一开馆时间");
    }
    let approved = Message::User("核对第1版，周一8点开馆".into());
    assert_eq!(contexts[0].messages, std::slice::from_ref(&approved));
    let [input, Message::Assistant(reply), result] = contexts[1].messages.as_slice() else {
        panic!("检查历史混入额外消息")
    };
    assert_eq!(input, &approved);
    assert!(reply.text.is_empty() && reply.reasoning.is_empty() && reply.images.is_empty());
    assert_eq!(reply.calls.len(), 1);
    assert_eq!(reply.calls[0].id, "op1");
    assert_eq!(reply.calls[0].name, "hours");
    assert_eq!(reply.calls[0].arguments, json!({}));
    assert_eq!(
        result,
        &Message::Tool {
            id: "op1".into(),
            content: "值班表周一10点，内部核对".into(),
            failed: false
        }
    );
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
    isolated_reader(&desk);
    let (author, sends) = desk.author_trace();
    assert_eq!((author.len(), sends), (4, 4));
    for context in author {
        only_tool(context, "save", "保存本次核准的公告");
    }
    let resumed = &author[2].messages;
    assert_eq!(resumed.len(), 5);
    assert_eq!(resumed[0], Message::User(PRIVATE.into()));
    assert_eq!(resumed[..3], author[1].messages);
    assert!(matches!(&resumed[3],Message::Assistant(r) if r.text=="save 私有说明"));
    assert_eq!(resumed[4], Message::User("退回第1版，周一应为10点".into()));
    assert_eq!(author[3].messages[..5], *resumed);
}

async fn refused(desk: &mut Desk, r: Request, why: Refusal) {
    let state = |d: &Desk| {
        (
            d.next_step(),
            d.remaining(),
            d.saved(),
            d.schedule(),
            d.author_trace().0.len(),
            d.author_trace().1,
            d.reader_trace().0.len(),
            d.reader_trace().1,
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
        assert_eq!(desk.reader_trace().1, 0);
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
async fn cancellation_is_settled_and_a_lost_report_freezes_the_balance() {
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
    let mut desk = Desk::new(limits(6, 3), Reviewer::Normal);
    tokio::select! {
        biased;
        _ = desk.submit(draft(8),Cancellation::new()) => panic!("首轮未挂起"),
        () = std::future::ready(()) => (),
    }
    assert_eq!(desk.author_trace().0.len(), 1);
    assert_eq!(desk.remaining(), None);
    refused(&mut desk, Check(1), Refusal::Order).await;
    refused(&mut desk, draft(8), Refusal::Order).await;
}
