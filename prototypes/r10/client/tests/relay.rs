use loushang::ai::{CallError, Message, Transport};
use relay::{Desk, Error, Retry, Ticket};
use reviewer::*;
use std::sync::Arc;

struct Authority {
    host: loushang::apphost::selection::Host,
    reply: loushang::ai::Reply,
    revision: u64,
}
impl Authority {
    async fn run(
        &self,
        desk: &mut Desk,
        ticket: Ticket,
    ) -> std::result::Result<loushang::ai::Reply, Error> {
        desk.run(
            ticket,
            self.host.current().unwrap(),
            source(&self.reply, self.revision),
        )
        .await
    }
}

async fn queued(
    desk: &mut Desk,
    base: &str,
    account: &str,
    revision: u64,
    responses: bool,
    retry: Retry,
) -> Result<(Ticket, Arc<Inbox>, Authority)> {
    let host = select(base, account, responses)?;
    let choice = host.current().unwrap();
    let reply = original(&choice.model).await?;
    assert_eq!(reply.reasoning, "私有推理");
    let inbox = Inbox::new(choice)?;
    let p = desk.preview(
        choice,
        source(&reply, revision),
        QUESTION,
        retry,
        inbox.clone(),
    )?;
    assert_eq!(p.review().excerpt, NOTE);
    assert_eq!(p.review().revision, revision);
    assert_eq!(p.review().retry, retry);
    Ok((
        desk.approve(p)?,
        inbox,
        Authority {
            host,
            reply,
            revision,
        },
    ))
}

fn counts(inbox: &Inbox) -> (usize, usize, usize) {
    let l = inbox.log.lock().unwrap();
    (l.prepared.len(), l.recorded.len(), l.received.len())
}

#[tokio::test]
async fn revoked_retry_cannot_borrow_again() -> Result<()> {
    let mut desk = Desk::default();
    let (ticket, inbox, now) = queued(&mut desk, ADDRESS, "blue", 9, false, Retry::Once).await?;
    {
        let mut log = inbox.log.lock().unwrap();
        log.first_error = Some(CallError::Unavailable);
        log.revoke = Some((At::Receive, desk.revoker()?));
    }
    let result = now.run(&mut desk, ticket).await;
    assert_eq!(counts(&inbox), (1, 1, 1));
    assert_eq!(result, Err(Error::Call(CallError::Cancelled)));
    let log = inbox.log.lock().unwrap();
    assert_eq!(
        log.finished,
        [(
            log.recorded[0].0.clone(),
            vec![Transport::HttpStatus(503), Transport::Unknown]
        )]
    );
    Ok(())
}

#[tokio::test]
async fn explicit_retry_preserves_selected_bytes_and_call() -> Result<()> {
    for responses in [false, true] {
        let mut desk = Desk::default();
        let (ticket, inbox, now) =
            queued(&mut desk, ADDRESS, "gold", 9, responses, Retry::Once).await?;
        inbox.log.lock().unwrap().first_error = Some(CallError::Unavailable);
        let reply = now.run(&mut desk, ticket).await?;
        assert_eq!(reply.text, "已核对");
        assert_eq!(counts(&inbox), (2, 2, 2));
        assert_eq!(Arc::strong_count(&inbox), 1);
        let l = inbox.log.lock().unwrap();
        let expected = [
            Message::AssistantText(NOTE.into()),
            Message::User(QUESTION.into()),
        ];
        let id = &l.recorded[0].0;
        assert!(!id.is_empty());
        let rows = serde_json::json!([{"role":"assistant","content":NOTE},{"role":"user","content":QUESTION}]);
        let body = if responses {
            serde_json::json!({"model":"writer","stream":false,"input":rows,"reasoning":{"effort":"high"},"store":false})
        } else {
            serde_json::json!({"model":"writer","stream":false,"messages":rows,"reasoning_effort":"high"})
        };
        for (i, (call, n, msg, packet)) in l.recorded.iter().enumerate() {
            assert_eq!(*n as usize, i + 1);
            assert_eq!(call, id);
            assert_eq!(l.prepared[i], expected);
            assert_eq!(*msg, expected);
            assert_eq!(packet, &l.received[i]);
            assert_eq!(packet["body"], body);
            assert_eq!(packet["headers"], serde_json::json!({}));
        }
        assert_eq!(
            l.finished,
            [(
                id.clone(),
                vec![Transport::HttpStatus(503), Transport::HttpStatus(200)]
            )]
        );
    }
    Ok(())
}

#[tokio::test]
async fn queue_and_permit_expire_even_on_return() -> Result<()> {
    let mut desk = Desk::default();
    let (old, first, _) = queued(&mut desk, ADDRESS, "blue", 7, false, Retry::Never).await?;
    let token = desk.revoker()?;
    let (moved, second, _) = queued(&mut desk, OTHER, "blue", 7, false, Retry::Never).await?;
    let (back, current, now) = queued(&mut desk, ADDRESS, "blue", 7, false, Retry::Never).await?;
    let mut stranger = Desk::default();
    let (foreign, third, _) =
        queued(&mut stranger, ADDRESS, "blue", 7, false, Retry::Never).await?;
    token.revoke();
    for (ticket, inbox) in [(old, first), (moved, second), (foreign, third)] {
        assert_eq!(now.run(&mut desk, ticket).await, Err(Error::Stale));
        assert_eq!(counts(&inbox), (0, 0, 0));
        assert_eq!(Arc::strong_count(&inbox), 1);
    }
    now.run(&mut desk, back).await?;
    assert_eq!(counts(&current), (1, 1, 1));
    Ok(())
}

#[tokio::test]
async fn revoke_between_borrows() -> Result<()> {
    for (point, counts_after, error) in [
        (At::Prepare, (1, 0, 0), CallError::Recording),
        (At::Record, (1, 1, 0), CallError::Cancelled),
    ] {
        let mut desk = Desk::default();
        let (ticket, inbox, now) =
            queued(&mut desk, ADDRESS, "gold", 9, false, Retry::Once).await?;
        inbox.log.lock().unwrap().revoke = Some((point, desk.revoker()?));
        assert_eq!(now.run(&mut desk, ticket).await, Err(Error::Call(error)));
        assert_eq!(counts(&inbox), counts_after);
    }
    Ok(())
}

#[tokio::test]
async fn check_current_source_and_target_before_using_queue() -> Result<()> {
    for changed in 0..4 {
        let mut desk = Desk::default();
        let (ticket, inbox, mut now) =
            queued(&mut desk, ADDRESS, "blue", 7, false, Retry::Never).await?;
        match changed {
            0 => now.revision += 1,
            1 => now.reply.text = now.reply.text.replace("已修复", "待核验"),
            2 => now.host = select(ADDRESS, "gold", false)?,
            _ => now.host = select(OTHER, "blue", false)?,
        }
        assert_eq!(now.run(&mut desk, ticket).await, Err(Error::Stale));
        assert_eq!(counts(&inbox), (0, 0, 0));
    }
    Ok(())
}

#[tokio::test]
async fn stale_ticket_does_not_mask_current_drift() -> Result<()> {
    let mut desk = Desk::default();
    let (old, _, _) = queued(&mut desk, ADDRESS, "blue", 9, false, Retry::Never).await?;
    let (current, inbox, now) = queued(&mut desk, ADDRESS, "blue", 9, false, Retry::Never).await?;
    let mut other = Desk::default();
    let (_, _, changed) = queued(&mut other, OTHER, "blue", 9, false, Retry::Never).await?;
    assert_eq!(changed.run(&mut desk, old).await, Err(Error::Stale));
    assert_eq!(now.run(&mut desk, current).await, Err(Error::Stale));
    assert_eq!(counts(&inbox), (0, 0, 0));
    Ok(())
}

#[tokio::test]
async fn refused_retry_and_unknown_outcome_stay_closed() -> Result<()> {
    for (policy, reason) in [
        (Retry::Never, CallError::Unavailable),
        (Retry::Once, CallError::OutcomeUnknown),
    ] {
        let mut desk = Desk::default();
        let (ticket, inbox, now) = queued(&mut desk, ADDRESS, "blue", 7, false, policy).await?;
        inbox.log.lock().unwrap().first_error = Some(reason.clone());
        assert_eq!(now.run(&mut desk, ticket).await, Err(Error::Call(reason)));
        assert_eq!(counts(&inbox), (1, 1, 1));
        desk.revoke();
        let result = desk.preview(
            now.host.current().unwrap(),
            source(&now.reply, 7),
            QUESTION,
            Retry::Never,
            inbox.clone(),
        );
        assert_eq!(result.err(), Some(Error::CheckRequired));
    }
    Ok(())
}

#[tokio::test]
async fn reject_invalid_scope_and_recover() -> Result<()> {
    let mut desk = Desk::default();
    let (old, inbox, now) = queued(&mut desk, ADDRESS, "blue", 9, false, Retry::Never).await?;
    let choice = now.host.current().unwrap();
    let preview = |d: &mut Desk, s| d.preview(choice, s, QUESTION, Retry::Never, inbox.clone());
    let mut bad = source(&now.reply, 9);
    bad.bytes.start += 2; // 跳过前导 ASCII 空格，落到“已”的内部。
    assert_eq!(preview(&mut desk, bad).err(), Some(Error::Source));
    assert_eq!(now.run(&mut desk, old).await, Err(Error::Stale));
    let mut changed = now.reply.clone();
    changed.stop = loushang::ai::Stop::Length;
    assert_eq!(
        preview(&mut desk, source(&changed, 9)).err(),
        Some(Error::Source)
    );
    let wrong = select(ADDRESS, "gold", false)?;
    assert_eq!(
        desk.preview(
            wrong.current().unwrap(),
            source(&now.reply, 9),
            QUESTION,
            Retry::Never,
            inbox.clone()
        )
        .err(),
        Some(Error::Target)
    );
    let pending = preview(&mut desk, source(&now.reply, 9))?;
    desk.revoker()?.revoke();
    assert_eq!(desk.approve(pending).err(), Some(Error::Stale));
    let fresh = preview(&mut desk, source(&now.reply, 9))?;
    let ticket = desk.approve(fresh)?;
    assert_eq!(counts(&inbox), (0, 0, 0));
    now.run(&mut desk, ticket).await?;
    assert_eq!(counts(&inbox), (1, 1, 1));
    Ok(())
}

#[test]
fn errors_distinguish_reapproval_from_reconciliation() {
    for (error, hint) in [
        (Error::Stale, "重新核对原文和收件方"),
        (Error::Source, "已完成回复"),
        (Error::Target, "核对账号和目标"),
        (Error::CheckRequired, "不能再次提交"),
        (Error::Call(CallError::OutcomeUnknown), "OutcomeUnknown"),
    ] {
        let message = error.to_string();
        assert!(message.contains(hint));
        for secret in [ADDRESS, NOTE, QUESTION, "私有推理"] {
            assert!(!message.contains(secret));
        }
    }
}
