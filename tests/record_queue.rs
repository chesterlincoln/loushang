#[path = "../scripts/record-consumer/desk.rs"]
mod desk;

use desk::{Mode, ResultBox, exercise};
use loushang::{
    agent::{Exit, Failure},
    ai::Transport,
    harness::model_input::gate::{Fault, Observation, Refusal},
    production::handoff::Status::{Confirmed, Visible},
};

#[test]
fn tool_round_keeps_queue_and_retry_linked() -> ResultBox {
    let proof = exercise(Mode::Complete)?;
    assert_eq!(proof.exit, Ok(Exit::Complete));
    assert_eq!(proof.budget, Some((2, 1)));
    assert!(proof.controls);
    assert_eq!(proof.sent, 3);
    assert_eq!(proof.status, [Confirmed; 3]);
    let [first, tool, retry] = proof.book.attempts() else {
        panic!("expected three preparations")
    };
    assert_eq!([first.number(), tool.number(), retry.number()], [1, 1, 2]);
    assert_ne!(first.call_id(), tool.call_id());
    assert_eq!(tool.call_id(), retry.call_id());
    assert!(tool.sample() == retry.sample());
    assert_eq!(
        (
            tool.sample().begin,
            tool.sample().round,
            tool.sample().reply.head()
        ),
        (1, 2, 4)
    );
    assert_eq!(tool.sample().origin.session, "stock");
    assert_eq!(proof.replies, [Some(2), Some(5), Some(5)]);
    let second = proof.history.read(tool.confirmed().unwrap())?;
    let third = proof.history.read(retry.confirmed().unwrap())?;
    assert_eq!(second.input().logical(), third.input().logical());
    for record in [&second, &third] {
        let body: serde_json::Value = serde_json::from_slice(record.input().prepared())?;
        assert_eq!(
            body,
            serde_json::json!(["查库存", "stock", "十二本", "带单位"])
        );
    }
    assert_eq!(proof.fault, None);
    assert_eq!(proof.notices.reported, 2);
    assert_eq!(proof.follow, 0);
    assert_eq!(proof.reports.len(), 2);
    let Observation::Reported { outcome, attempts } = proof.reports[1].read() else {
        panic!("missing closure")
    };
    assert_eq!(outcome.call_id, retry.call_id());
    assert_eq!(attempts, [Transport::Unknown; 2]);
    Ok(())
}

#[test]
fn refusing_or_losing_confirmation_prevents_the_retry() -> ResultBox {
    for mode in [Mode::LostConfirm, Mode::LostAuthority] {
        let proof = exercise(mode)?;
        assert!(matches!(proof.exit, Ok(Exit::Failed(_))));
        assert!(proof.controls);
        assert_eq!(proof.sent, 2);
        assert_eq!(&proof.status[..2], [Confirmed; 2]);
        assert_eq!(proof.replies[1], None);
        if mode == Mode::LostConfirm {
            assert_eq!(proof.fault, Some(Fault::Confirm(Refusal::Storage)));
            assert_eq!(proof.status, [Confirmed, Confirmed, Visible]);
        } else {
            assert_eq!(proof.fault, Some(Fault::Intent(Refusal::Policy)));
            assert_eq!(proof.status.len(), 2);
        }
    }
    Ok(())
}

#[test]
fn after_reply_is_not_a_tool_continuation() -> ResultBox {
    let proof = exercise(Mode::FollowUp)?;
    assert_eq!(proof.follow, 1);
    assert_eq!(proof.fault, None);
    assert_eq!(proof.exit, Ok(Exit::Failed(Failure::Policy)));
    assert!(proof.controls);
    assert_eq!(proof.status, [Confirmed; 3]);
    assert_eq!(proof.sent, 3);
    assert_eq!(proof.reports.len(), 2);
    Ok(())
}

#[test]
fn final_delivery_failed_but_the_audit_survived() -> ResultBox {
    let proof = exercise(Mode::LostResult)?;
    assert!(proof.reopened);
    assert_eq!(proof.exit, Err(Failure::Policy));
    assert_eq!(proof.budget, None);
    assert_eq!(proof.fault, None);
    assert_eq!(proof.sent, 3);
    assert_eq!(proof.replies, [Some(2), Some(5), Some(5)]);
    assert_eq!(proof.status, [Confirmed; 3]);
    assert_eq!(proof.notices.reported, 2);
    Ok(())
}

#[test]
fn a_missing_notification_is_not_a_report() -> ResultBox {
    let proof = exercise(Mode::MissingNotice)?;
    assert_eq!(proof.exit, Ok(Exit::Complete));
    assert_eq!(proof.budget, Some((2, 1)));
    assert_eq!(proof.sent, 3);
    assert_eq!(proof.reports.len(), 2);
    assert_eq!(proof.notices.reported, 1);
    assert_eq!(proof.notices.missing, 1);
    assert_eq!(proof.notices.conflict, 0);
    assert!(matches!(proof.reports[1].read(), Observation::Missing));
    Ok(())
}

#[test]
fn unacknowledged_intent_has_no_preparation_or_send() -> ResultBox {
    let proof = exercise(Mode::IntentOnly)?;
    assert_eq!(proof.fault, Some(Fault::Intent(Refusal::Storage)));
    assert_eq!(proof.sent, 2);
    assert_eq!(proof.budget, Some((2, 1)));
    assert_eq!(
        proof.status,
        [
            Confirmed,
            Confirmed,
            loushang::production::handoff::Status::IntentOnly
        ]
    );
    assert_eq!(proof.replies, [Some(2), None, None]);
    assert!(proof.history.position(3).is_none());
    Ok(())
}

#[test]
fn unfinished_collection_keeps_the_original_history() -> ResultBox {
    unfinished(Mode::Interrupted)
}

#[test]
fn missing_queue_after_publish_cannot_reserve_a_second_sample() -> ResultBox {
    unfinished(Mode::LostTail)
}

fn unfinished(mode: Mode) -> ResultBox {
    let proof = exercise(mode)?;
    assert!(!proof.reopened);
    assert_eq!(proof.exit, Err(Failure::Storage));
    assert_eq!(proof.budget, None);
    assert!(proof.controls);
    assert_eq!(proof.status, [Confirmed]);
    assert_eq!(proof.sent, 1);
    assert_eq!(proof.notices.reported, 1);
    assert_eq!(proof.replies, [Some(2)]);
    assert_eq!(proof.fault, None);
    Ok(())
}
