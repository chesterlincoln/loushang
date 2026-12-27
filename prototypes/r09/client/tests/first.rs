use first_choice::*;
use loushang::ai::{CallError, ModelSource, Protocol::*, Reasoning, ResolvedReasoning};
use reader::*;

const CHAT: &str = "https://mock.example.org/v1/chat/completions";
const RESP: &str = "https://mock.example.org/v1/responses";

fn offer(host: &mut Host) -> Result<Preview, Error> {
    host.preview(
        Some(&DRAFT.parse().unwrap()),
        Reasoning::Effort("high".into()),
        "check",
    )
}

fn configured() -> (Host, Grant) {
    let config = settings(OpenAiCompletions, true).unwrap();
    let blue = grant(
        config.models.catalog().resolve(DRAFT).unwrap(),
        "Blue",
        CHAT,
    );
    let mut host = Host::new(config);
    host.authorize(blue.clone());
    (host, blue)
}

#[test]
fn first_submission_and_account_change() {
    assert_eq!(
        settings(OpenAiCompletions, false)
            .unwrap()
            .pick(None)
            .unwrap()
            .0
            .id()
            .to_string(),
        USER
    );
    for (wire, url) in [(OpenAiCompletions, CHAT), (OpenAiResponses, RESP)] {
        let config = settings(wire, true).unwrap();
        let (default, origin) = config.pick(None).unwrap();
        assert_eq!(origin, Origin::Project);
        assert_eq!(default.id().to_string(), PROJECT);
        let model = config.models.catalog().resolve(DRAFT).unwrap().clone();
        let mut host = Host::new(config);
        host.authorize(grant(&model, "Blue", url));
        let rejected = offer(&mut host).unwrap();
        let old = rejected.choice().version;
        assert_eq!(rejected.text(), "check");
        host.reject(rejected).unwrap();
        assert!(host.current().is_none());
        let proposal = offer(&mut host).unwrap();
        assert!(proposal.choice().version > old);
        let (ticket, save) = host
            .confirm(proposal, |id| {
                assert_eq!(id.to_string(), DRAFT);
                Err(std::io::ErrorKind::PermissionDenied.into())
            })
            .unwrap();
        assert_eq!(save, Err(std::io::ErrorKind::PermissionDenied));
        let choice = host.current().unwrap();
        assert_eq!(choice.origin, Origin::Draft);
        assert_eq!(choice.model.source(), ModelSource::User);
        assert_eq!(choice.model.id().to_string(), DRAFT);
        assert_eq!(choice.model.protocol(), wire);
        assert_eq!(choice.account, "Blue");
        assert_eq!(choice.url, url);
        assert_eq!(
            choice.effective,
            ResolvedReasoning::Enabled {
                effort: Some("high".into())
            }
        );
        let mut received = vec![];
        host.start_first(ticket, |packet| received.push(packet))
            .unwrap();
        host.authorize(grant(&model, "Gold", url));
        let next = offer(&mut host).unwrap();
        let (second, saved) = host.confirm(next, |_| Ok(())).unwrap();
        assert_eq!(saved, Ok(()));
        assert_eq!(host.current().unwrap().account, "Gold");
        let refused = host
            .start_first(second, |packet| received.push(packet))
            .unwrap_err();
        assert_eq!(refused, Error::Started);
        assert_eq!(
            refused.to_string(),
            "此流程已首发，本次未提交。请查首条请求"
        );
        assert_eq!(received.len(), 1);
        let packet = &received[0];
        assert_eq!(packet.account, "Blue");
        assert_eq!(packet.url, url);
        assert_eq!(packet.body["model"], "writer");
        if wire == OpenAiCompletions {
            assert_eq!(packet.body["reasoning_effort"], "high");
            assert_eq!(packet.body["messages"][0]["content"], "check");
        } else {
            assert_eq!(packet.body["reasoning"]["effort"], "high");
            assert_eq!(packet.body["input"][0]["content"], "check");
        }
    }
}

#[test]
fn queued_request_does_not_survive_regrant_even_for_identical_account() {
    let (mut host, blue) = configured();
    let proposal = offer(&mut host).unwrap();
    let (ticket, _) = host.confirm(proposal, |_| Ok(())).unwrap();
    host.revoke();
    assert!(matches!(
        offer(&mut host),
        Err(Error::Request(CallError::Authentication))
    ));
    host.authorize(blue);
    assert_eq!(
        host.start_first(ticket, |_| panic!("stale request reached receiver")),
        Err(Error::Stale)
    );
    let again = offer(&mut host).unwrap();
    let (ticket, _) = host.confirm(again, |_| Ok(())).unwrap();
    let mut accepted = false;
    host.start_first(ticket, |_| accepted = true).unwrap();
    assert!(accepted);
}

#[test]
fn stable_id_does_not_authorize_a_new_protocol_or_destination() {
    let (mut host, blue) = configured();
    let proposal = offer(&mut host).unwrap();
    let (queued, _) = host.confirm(proposal, |_| Ok(())).unwrap();
    let config = settings(OpenAiResponses, true).unwrap();
    let next = config.models.catalog().resolve(DRAFT).unwrap().clone();
    host.replace(config);
    host.authorize(blue);
    assert!(matches!(
        offer(&mut host),
        Err(Error::Request(CallError::Authentication))
    ));
    host.authorize(grant(&next, "Blue", CHAT));
    assert!(matches!(
        offer(&mut host),
        Err(Error::Request(CallError::Authentication))
    ));
    host.authorize(grant(&next, "Gold", RESP));
    let revised = offer(&mut host).unwrap();
    host.reject(revised).unwrap();
    assert_eq!(host.current().unwrap().url, CHAT);
    assert_eq!(
        host.start_first(queued, |_| panic!("rerouted")),
        Err(Error::Stale)
    );
}

#[test]
fn edits_cancellation_and_foreign_host_fence_confirmation() {
    let (mut host, _) = configured();
    let (mut foreign, _) = configured();
    let pending = offer(&mut host).unwrap();
    let _own = offer(&mut foreign).unwrap();
    assert!(matches!(
        foreign.confirm(pending, |_| panic!("unexpected save")),
        Err(Error::Stale)
    ));
    let old = offer(&mut host).unwrap();
    let bad = host.preview(
        Some(&DRAFT.parse().unwrap()),
        Reasoning::Effort("unknown".into()),
        "edited",
    );
    assert!(matches!(bad, Err(Error::Request(CallError::Unsupported))));
    assert!(matches!(
        host.confirm(old, |_| panic!("unexpected save")),
        Err(Error::Stale)
    ));
    let cancelled = offer(&mut host).unwrap();
    host.cancel();
    assert!(matches!(
        host.confirm(cancelled, |_| panic!("unexpected save")),
        Err(Error::Stale)
    ));
    assert!(host.current().is_none());
}

#[test]
fn wrong_address_rejected_and_regrant_does_not_revive_ticket() {
    let (mut host, blue) = configured();
    let preview = offer(&mut host).unwrap();
    let (ticket, _) = host.confirm(preview, |_| Ok(())).unwrap();
    let mut wrong = blue.clone();
    wrong.url = "https://other.example.org/v1/chat/completions".into();
    host.authorize(wrong);
    host.authorize(blue.clone());
    assert_eq!(
        host.start_first(ticket, |_| panic!("reused")),
        Err(Error::Stale)
    );
    host.authorize(grant(
        &blue.model,
        "Blue",
        "https://other.example.org/v1/chat/completions",
    ));
    assert!(matches!(
        offer(&mut host),
        Err(Error::Request(CallError::Authentication))
    ));
}

#[test]
fn explicit_missing_and_invalid_drafts_do_not_fall_back() {
    let (mut host, _) = configured();
    let preview = |host: &mut Host, id: &str, text: &str| {
        host.preview(Some(&id.parse().unwrap()), Reasoning::Default, text)
    };
    assert!(matches!(
        preview(&mut host, "lab:west:missing", "ping"),
        Err(Error::Missing)
    ));
    assert!(matches!(
        preview(&mut host, DRAFT, "  "),
        Err(Error::Request(CallError::InvalidInput))
    ));
    assert!(matches!(
        preview(&mut host, DRAFT, &"a".repeat(65_537)),
        Err(Error::Request(CallError::Limit))
    ));
    assert!(host.current().is_none());
}

#[test]
fn ticket_is_bound_to_host_and_account_even_without_another_preview() {
    let (mut a, blue) = configured();
    let (mut b, _) = configured();
    let pending = offer(&mut a).unwrap();
    let (ticket, _) = a.confirm(pending, |_| Ok(())).unwrap();
    let _same_version = offer(&mut b).unwrap();
    assert_eq!(
        b.start_first(ticket, |_| panic!("foreign request delivered")),
        Err(Error::Stale)
    );
    let pending = offer(&mut a).unwrap();
    let (ticket, _) = a.confirm(pending, |_| Ok(())).unwrap();
    a.authorize(grant(&blue.model, "Gold", CHAT));
    assert_eq!(
        a.start_first(ticket, |_| panic!("account substituted")),
        Err(Error::Stale)
    );
}

#[test]
fn stale_and_foreign_tickets_stay_stale_after_first_submission() {
    let (mut host, blue) = configured();
    let (mut other, _) = configured();
    let confirm = |session: &mut Host, text: &str| {
        let preview = session
            .preview(Some(blue.model.id()), Reasoning::Default, text)
            .unwrap();
        let (ticket, preference) = session.confirm(preview, |_| Ok(())).unwrap();
        preference.unwrap();
        ticket
    };
    let old = confirm(&mut host, "obsolete");
    let gold = grant(&blue.model, "Gold", CHAT);
    host.authorize(gold.clone());
    let current = confirm(&mut host, "approved");
    let mut inbox = Vec::new();
    host.start_first(current, |packet| inbox.push(packet))
        .unwrap();
    let version = host.current().unwrap().version;

    // 另一个宿主的账号、模型与显示版本均相同，仍无权投递。
    drop(confirm(&mut other, "unused"));
    other.authorize(gold);
    let foreign = confirm(&mut other, "foreign");
    assert_eq!(other.current().unwrap().version, version);
    let results = [old, foreign].map(|ticket| {
        let result = host.start_first(ticket, |packet| inbox.push(packet));
        let now = host.current().unwrap();
        assert_eq!(now.version, version);
        assert_eq!(now.account, "Gold");
        assert_eq!(inbox.len(), 1);
        result
    });
    let packet = &inbox[0];
    assert_eq!(packet.account, "Gold");
    assert_eq!(packet.url, CHAT);
    assert_eq!(packet.body["model"], "writer");
    let messages = packet.body["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["role"], "user");
    assert_eq!(messages[0]["content"], "approved");
    assert_eq!(results, [Err(Error::Stale), Err(Error::Stale)]);
}
