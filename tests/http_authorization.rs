use loushang::ai::*;

fn preview(adapter: &impl Adapter, model: &Model) -> Result<serde_json::Value, CallError> {
    adapter.prepare(Request {
        model,
        context: &Context::user("ping"),
        streaming: false,
        generation: &Generation::default(),
        schema: None,
    })
}

#[test]
fn same_name_never_transfers_a_grant() {
    let source = include_str!("../data/lab.json");
    let original = Catalog::from_json(source).unwrap();
    let expected = original.resolve("lab:west:writer").unwrap().clone();
    let routes = [
        source.replace("inference.example.org", "other.example.org"),
        source.replace("openai-completions", "openai-responses"),
        source.replace("openai-completions", "anthropic-messages"),
        source.replace(
            "https://inference.example.org/v1",
            "https://inference.example.org/v2",
        ),
        source.to_owned(),
    ];
    for route in routes {
        let catalog = Catalog::from_json(&route).unwrap();
        let target = catalog.resolve("lab:west:writer").unwrap();
        let approved = expected.clone();
        let adapter = HttpAdapter::api_key(target, "private-key")
            .unwrap()
            .with_authorization("private-blue", move |model, url, account| {
                model == &approved
                    && url == "https://inference.example.org/v1/chat/completions"
                    && account == "private-blue"
            })
            .unwrap();
        let result = preview(&adapter, target);
        if route == source {
            assert!(!result.unwrap().to_string().contains("private-"));
        } else {
            assert_eq!(result, Err(CallError::Authentication));
            assert_eq!(preview(&adapter, &expected), Err(CallError::Authentication));
        }
    }
}

#[test]
fn explicit_account_header_and_local_identity_must_agree() {
    let catalog = Catalog::builtin().unwrap();
    let coding = catalog
        .models()
        .find(|m| m.id().provider() == "openai" && m.id().endpoint() == "coding-responses")
        .unwrap();
    let bound =
        || HttpAdapter::bearer_with_account(coding, "private-token", "private-blue").unwrap();
    for wrong in ["private-Blue", "other"] {
        assert!(matches!(
            bound().with_authorization(wrong, |_, _, _| true),
            Err(CallError::Authentication)
        ));
    }
    for invalid in ["", "a b", "x\n", &"a".repeat(129)] {
        assert!(matches!(
            HttpAdapter::bearer(coding, "private-token")
                .unwrap()
                .with_authorization(invalid, |_, _, _| true),
            Err(CallError::Authentication)
        ));
    }
    let bound = bound()
        .with_authorization("private-blue", |model, url, account| {
            model.protocol() == Protocol::OpenAiResponses
                && url == "https://chatgpt.com/backend-api/codex/responses"
                && account == "private-blue"
        })
        .unwrap();
    assert!(
        !preview(&bound, coding)
            .unwrap()
            .to_string()
            .contains("private-")
    );
}

#[test]
fn canonical_destination_and_each_preview_are_checked() {
    use std::sync::{
        Arc,
        atomic::{AtomicU64, Ordering::SeqCst},
    };
    let source = include_str!("../data/lab.json")
        .replace(
            "inference.example.org/v1",
            "INFERENCE.example.org:443/a/../v1/",
        )
        .replace("openai-completions", "anthropic-messages");
    let catalog = Catalog::from_json(&source).unwrap();
    let target = catalog.resolve("lab:west:writer").unwrap();
    let clock = Arc::new(AtomicU64::new(9));
    let make = |account: &str| {
        let now = clock.clone();
        HttpAdapter::api_key(target, "private-key")
            .unwrap()
            .with_authorization(account, move |model, url, who| {
                now.load(SeqCst) < 10
                    && who == "blue"
                    && model.protocol() == Protocol::AnthropicMessages
                    && url == "https://inference.example.org/v1/v1/messages"
            })
            .unwrap()
    };
    let good = make("blue");
    assert_eq!(
        preview(&make("red"), target),
        Err(CallError::Authentication)
    );
    assert!(preview(&good, target).is_ok());
    clock.store(10, SeqCst);
    assert_eq!(preview(&good, target), Err(CallError::Authentication));
    drop(good);
    assert_eq!(Arc::strong_count(&clock), 1);
}
