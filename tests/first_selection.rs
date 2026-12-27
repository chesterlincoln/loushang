//! 受信宿主的公开消费契约。只用合成身份与内存受理端。
use loushang::ai::{
    Adapter, CallError, CatalogLayers, Context, Generation, HttpAdapter, Model, ModelSource,
    Protocol::{self, OpenAiCompletions, OpenAiResponses},
    Reasoning, Request, ResolvedReasoning,
};
use loushang::apphost::selection::{Error, Host, Origin, Preference, Preview, Settings, Ticket};
use serde_json::{Value, json};
use std::{
    cell::Cell,
    io::ErrorKind::{PermissionDenied, TimedOut},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
};

const CHAT: &str = "https://mock.example.org/v1/chat/completions";
const RESP: &str = "https://mock.example.org/v1/responses";
const USER: &str = "deepseek:openai-completions:deepseek-flash";
const PROJECT: &str = "deepseek:openai-completions:deepseek-v4-pro";
const DRAFT: &str = "lab:west:writer";

fn settings(wire: Protocol, project: bool) -> Settings {
    let doc = json!({"bindings":[{
        "id":DRAFT,"displayName":"Writer","baseUrl":"https://mock.example.org/v1",
        "protocol":wire.to_string(),"capabilities":{
            "contextWindow":8192,"input":["text"],"output":["text"],"stream":true,
            "toolUse":false,"reasoning":true,"reasoningEfforts":["low","high"],
            "structuredOutput":false,"attachment":false,"temperature":false}
    }]})
    .to_string();
    Settings {
        models: CatalogLayers {
            user: &[&doc],
            project: &[],
        }
        .build_with_origins()
        .unwrap(),
        user: USER.parse().unwrap(),
        project: project.then(|| PROJECT.parse().unwrap()),
    }
}

fn authorize(host: &mut Host, model: &Model, account: &str, url: &str) {
    host.authorize(
        HttpAdapter::api_key(model, "synthetic").unwrap(),
        account,
        url,
        || true,
    )
    .unwrap();
}

fn configured() -> (Host, Model) {
    let config = settings(OpenAiCompletions, true);
    let model = config.models.catalog().resolve(DRAFT).unwrap().clone();
    let mut host = Host::new(config, 65_536);
    authorize(&mut host, &model, "Blue", CHAT);
    (host, model)
}

fn offer(host: &mut Host, text: &str) -> Result<Preview, Error> {
    host.preview(
        Some(&DRAFT.parse().unwrap()),
        Reasoning::Effort("high".into()),
        text,
    )
}

fn confirm(host: &mut Host, text: &str) -> Ticket {
    let preview = offer(host, text).unwrap();
    host.confirm(preview).unwrap()
}

// 在受理端独立编码，核对交接的精确原文与原档。库不向受理端公开内部 HTTP 报文。
struct Packet {
    account: String,
    url: String,
    body: Value,
}

fn record(preview: &Preview) -> Packet {
    let c = preview.choice();
    let adapter = HttpAdapter::api_key(&c.model, "sink").unwrap();
    let generation = Generation {
        reasoning: c.requested.clone(),
        ..Generation::default()
    };
    let prepared = adapter
        .prepare(Request {
            model: &c.model,
            context: &Context::user(preview.text()),
            generation: &generation,
            streaming: false,
            schema: None,
        })
        .unwrap();
    Packet {
        account: c.account.clone(),
        url: c.url.clone(),
        body: prepared["body"].clone(),
    }
}

#[test]
fn first_submission_and_account_change() {
    let personal = settings(OpenAiCompletions, false);
    let (default, origin) = personal.pick(None).unwrap();
    assert_eq!(origin, Origin::User);
    assert_eq!(default.id().to_string(), USER);
    for (wire, url) in [(OpenAiCompletions, CHAT), (OpenAiResponses, RESP)] {
        let config = settings(wire, true);
        let (default, origin) = config.pick(None).unwrap();
        assert_eq!(origin, Origin::Project);
        assert_eq!(default.id().to_string(), PROJECT);
        let model = config.models.catalog().resolve(DRAFT).unwrap().clone();
        let mut host = Host::new(config, 65_536);
        authorize(&mut host, &model, "Blue", url);
        let rejected = offer(&mut host, "check").unwrap();
        let old = rejected.choice().version;
        assert_eq!(rejected.text(), "check");
        host.reject(rejected).unwrap();
        assert!(host.current().is_none());
        let ticket = confirm(&mut host, "check");
        let choice = host.current().unwrap();
        assert!(choice.version > old);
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
        assert_delivery(host, ticket, &model, url, wire);
    }
}

fn assert_delivery(mut host: Host, ticket: Ticket, model: &Model, url: &str, wire: Protocol) {
    let mut received = vec![];
    let admitted = Cell::new(false);
    let save = host
        .start_first(
            ticket,
            |p| {
                received.push(record(p));
                admitted.set(true);
                Ok(())
            },
            Some(&mut |id| {
                assert!(admitted.get());
                assert_eq!(id.to_string(), DRAFT);
                Err(PermissionDenied.into())
            }),
        )
        .unwrap();
    assert_eq!(save, Preference::Failed(PermissionDenied));
    assert_eq!(host.current().unwrap().account, "Blue");
    authorize(&mut host, model, "Gold", url);
    let second = confirm(&mut host, "next");
    let refused = host
        .start_first(
            second,
            |p| {
                received.push(record(p));
                Ok(())
            },
            Some(&mut |_| panic!("unexpected save")),
        )
        .unwrap_err();
    assert_eq!(refused, Error::Started);
    assert_eq!(
        refused.to_string(),
        "此流程已首发，本次未提交。请查首条请求"
    );
    assert_eq!(host.current().unwrap().account, "Gold");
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

fn stale(host: &mut Host, ticket: Ticket) {
    assert_eq!(
        host.start_first(
            ticket,
            |_| panic!("misdelivery"),
            Some(&mut |_| panic!("unexpected save"))
        ),
        Err(Error::Stale)
    );
}

#[test]
fn stale_and_foreign_tickets_stay_stale_after_first_submission() {
    let (mut host, model) = configured();
    let (mut other, _) = configured();
    let old = confirm(&mut host, "obsolete");
    authorize(&mut host, &model, "Gold", CHAT);
    let current = confirm(&mut host, "approved");
    let mut inbox = vec![];
    let save = host
        .start_first(
            current,
            |p| {
                inbox.push(record(p));
                Ok(())
            },
            None,
        )
        .unwrap();
    assert_eq!(save, Preference::NotRequested);
    let version = host.current().unwrap().version;
    drop(confirm(&mut other, "unused"));
    authorize(&mut other, &model, "Gold", CHAT);
    let foreign = confirm(&mut other, "foreign");
    assert_eq!(other.current().unwrap().version, version);
    for ticket in [old, foreign] {
        stale(&mut host, ticket);
        let now = host.current().unwrap();
        assert_eq!(now.version, version);
        assert_eq!(now.account, "Gold");
        assert_eq!(inbox.len(), 1);
    }
    let packet = &inbox[0];
    assert_eq!(packet.account, "Gold");
    assert_eq!(packet.url, CHAT);
    assert_eq!(packet.body["model"], "writer");
    assert_eq!(
        packet.body["messages"],
        json!([{"role":"user","content":"approved"}])
    );
}

#[test]
fn queued_request_does_not_survive_regrant_even_for_identical_account() {
    let (mut host, model) = configured();
    let ticket = confirm(&mut host, "old");
    host.revoke();
    assert!(matches!(
        offer(&mut host, "blocked"),
        Err(Error::Request(CallError::Authentication))
    ));
    authorize(&mut host, &model, "Blue", CHAT);
    stale(&mut host, ticket);
    let again = confirm(&mut host, "again");
    let mut saved = 0;
    let outcome = host
        .start_first(
            again,
            |p| {
                assert_eq!(p.text(), "again");
                Ok(())
            },
            Some(&mut |_| {
                saved += 1;
                Ok(())
            }),
        )
        .unwrap();
    assert_eq!(outcome, Preference::Saved);
    assert_eq!(saved, 1);
}

#[test]
fn stable_id_does_not_authorize_a_new_protocol_or_destination() {
    let (mut host, blue) = configured();
    let queued = confirm(&mut host, "queued");
    let config = settings(OpenAiResponses, true);
    let next = config.models.catalog().resolve(DRAFT).unwrap().clone();
    host.replace(config);
    for (model, url) in [(&blue, CHAT), (&next, CHAT)] {
        authorize(&mut host, model, "Blue", url);
        assert!(matches!(
            offer(&mut host, "refuse"),
            Err(Error::Request(CallError::Authentication))
        ));
    }
    authorize(&mut host, &next, "Gold", RESP);
    let revised = offer(&mut host, "new").unwrap();
    host.reject(revised).unwrap();
    assert_eq!(host.current().unwrap().url, CHAT);
    stale(&mut host, queued);
}

#[test]
fn edits_cancellation_and_foreign_host_fence_confirmation() {
    let (mut a, model) = configured();
    let (mut b, _) = configured();
    let pending = offer(&mut a, "a").unwrap();
    let _own = offer(&mut b, "b").unwrap();
    assert!(matches!(b.confirm(pending), Err(Error::Stale)));
    let old = offer(&mut a, "old").unwrap();
    let bad = a.preview(
        Some(model.id()),
        Reasoning::Effort("unknown".into()),
        "edited",
    );
    assert!(matches!(bad, Err(Error::Request(CallError::Unsupported))));
    assert!(matches!(a.confirm(old), Err(Error::Stale)));
    let cancelled = offer(&mut a, "cancel").unwrap();
    a.cancel();
    assert!(matches!(a.confirm(cancelled), Err(Error::Stale)));
    assert!(a.current().is_none());
}

#[test]
fn wrong_address_rejected_and_regrant_does_not_revive_ticket() {
    let (mut host, model) = configured();
    let ticket = confirm(&mut host, "old");
    let other = "https://other.example.org/v1/chat/completions";
    authorize(&mut host, &model, "Blue", other);
    authorize(&mut host, &model, "Blue", CHAT);
    stale(&mut host, ticket);
    authorize(&mut host, &model, "Blue", other);
    assert!(matches!(
        offer(&mut host, "other"),
        Err(Error::Request(CallError::Authentication))
    ));
}

#[test]
fn explicit_missing_and_invalid_drafts_do_not_fall_back() {
    let (mut host, _) = configured();
    let missing = host.preview(
        Some(&"lab:west:missing".parse().unwrap()),
        Reasoning::Default,
        "check",
    );
    assert!(matches!(missing, Err(Error::Missing)));
    assert!(matches!(
        offer(&mut host, "  "),
        Err(Error::Request(CallError::InvalidInput))
    ));
    assert!(offer(&mut host, &"a".repeat(65_536)).is_ok());
    assert!(matches!(
        offer(&mut host, &"a".repeat(65_537)),
        Err(Error::Request(CallError::Limit))
    ));
    assert!(host.current().is_none());
}

#[test]
fn ticket_is_bound_to_host_and_account_even_without_another_preview() {
    let (mut a, model) = configured();
    let (mut b, _) = configured();
    let ticket = confirm(&mut a, "a");
    let _same = offer(&mut b, "b").unwrap();
    stale(&mut b, ticket);
    let ticket = confirm(&mut a, "a");
    authorize(&mut a, &model, "Gold", CHAT);
    stale(&mut a, ticket);
}

#[test]
fn admission_errors_never_save_or_blindly_retry() {
    for reason in [PermissionDenied, TimedOut] {
        let (mut host, _) = configured();
        let ticket = confirm(&mut host, "first");
        let mut attempts = 0;
        let result = host.start_first(
            ticket,
            |_| {
                attempts += 1;
                Err(std::io::Error::new(reason, "private"))
            },
            Some(&mut |_| panic!("saved before commit")),
        );
        assert_eq!(result, Err(Error::Admission(reason)));
        assert!(!result.unwrap_err().to_string().contains("private"));
        let next = confirm(&mut host, "next");
        assert_eq!(
            host.start_first(next, |_| panic!("blind retry"), None),
            Err(Error::CheckAdmission)
        );
        assert_eq!(attempts, 1);
    }
}

#[test]
fn loss_of_authority_blocks_confirmation_or_admission_and_releases_the_grant() {
    let (mut host, model) = configured();
    let alive = Arc::new(AtomicBool::new(true));
    let install = |host: &mut Host| {
        let status = alive.clone();
        host.authorize(
            HttpAdapter::api_key(&model, "mock").unwrap(),
            "Blue",
            CHAT,
            move || status.load(SeqCst),
        )
        .unwrap();
    };
    install(&mut host);
    let pending = offer(&mut host, "pending").unwrap();
    alive.store(false, SeqCst);
    assert!(matches!(host.confirm(pending), Err(Error::Stale)));
    assert!(host.current().is_none());
    host.revoke();
    assert_eq!(Arc::strong_count(&alive), 1);
    alive.store(true, SeqCst);
    install(&mut host);
    let ticket = confirm(&mut host, "first");
    alive.store(false, SeqCst);
    stale(&mut host, ticket);
    drop(host);
    assert_eq!(Arc::strong_count(&alive), 1);
}

#[test]
fn failed_account_change_does_not_restore_old_access() {
    let (mut host, model) = configured();
    let ticket = confirm(&mut host, "old");
    let err = host.authorize(
        HttpAdapter::api_key(&model, "mock").unwrap(),
        "invalid account",
        CHAT,
        || true,
    );
    assert_eq!(err, Err(Error::Request(CallError::Authentication)));
    stale(&mut host, ticket);
    assert!(matches!(
        offer(&mut host, "blocked"),
        Err(Error::Request(CallError::Authentication))
    ));
}

#[test]
fn confirmation_alone_does_not_admit_or_save() {
    let (mut host, _) = configured();
    let ticket = confirm(&mut host, "left in draft");
    drop(ticket);
    let next = confirm(&mut host, "chosen");
    let mut received = vec![];
    let saved = host
        .start_first(
            next,
            |p| {
                received.push(p.text().to_owned());
                Ok(())
            },
            None,
        )
        .unwrap();
    assert_eq!(received, ["chosen"]);
    assert_eq!(saved, Preference::NotRequested);
}

#[test]
fn withdrawal_during_final_preparation_blocks_admission() {
    use std::sync::atomic::AtomicUsize;
    let (mut host, model) = configured();
    let checks = Arc::new(AtomicUsize::new(0));
    let observed = checks.clone();
    host.authorize(
        HttpAdapter::api_key(&model, "fake").unwrap(),
        "Blue",
        CHAT,
        move || observed.fetch_add(1, SeqCst) < 3,
    )
    .unwrap();
    let ticket = confirm(&mut host, "first");
    // 预览、确认、核票通过，HTTP 准备时已撤销。
    let result = host.start_first(
        ticket,
        |_| panic!("unexpected admission"),
        Some(&mut |_| panic!("unexpected preference")),
    );
    assert_eq!(result, Err(Error::Request(CallError::Authentication)));
    assert_eq!(checks.load(SeqCst), 4);
}
