use loushang::ai::*;
use serde_json::{Value, json};

fn binding(
    api: &str,
    levels: Option<&[&str]>,
    required: Option<bool>,
    default: Option<&str>,
) -> Model {
    let mut doc: Value = serde_json::from_str(include_str!("../data/lab.json")).unwrap();
    let b = &mut doc["bindings"][0];
    b["protocol"] = json!(api);
    let c = &mut b["capabilities"];
    c["reasoning"] = json!(true);
    if let Some(values) = levels {
        c["reasoningEfforts"] = json!(values)
    }
    if let Some(value) = required {
        c["reasoningRequired"] = json!(value)
    }
    if let Some(effort) = default {
        b["defaults"] = json!({"reasoningEffort":effort})
    }
    Catalog::from_json(&doc.to_string())
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}
const APIS: [&str; 3] = [
    "openai-completions",
    "openai-responses",
    "anthropic-messages",
];
fn prepare(m: &Model, reasoning: Reasoning) -> Result<Value, CallError> {
    let adapter = match m.authentication() {
        Authentication::OAuthBearer => HttpAdapter::bearer(m, "offline"),
        _ => HttpAdapter::api_key(m, "offline"),
    }?;
    let p = adapter.prepare(Request {
        model: m,
        generation: &Generation {
            reasoning,
            ..Default::default()
        },
        context: &Context::user("why?"),
        streaming: false,
        schema: None,
    })?;
    Ok(p["body"].clone())
}

#[test]
fn all_protocols_must_distinguish_enable_from_the_off_default() {
    let mut wrong = vec![];
    for api in APIS {
        let m = binding(api, Some(&["none", "high"]), None, Some("none"));
        let body = prepare(&m, Reasoning::Enabled).unwrap();
        let effort = match api {
            "openai-responses" => &body["reasoning"]["effort"],
            "openai-completions" => &body["reasoning_effort"],
            _ => &body["output_config"]["effort"],
        };
        if effort != "high" {
            wrong.push(api)
        }
    }
    assert_eq!(wrong, Vec::<&str>::new());
}

#[test]
fn unspecified_is_not_the_same_as_optional_or_no_levels() {
    let unknown = binding(APIS[1], None, None, None);
    let optional = binding(APIS[1], None, Some(false), None);
    let switch_only = binding(APIS[1], Some(&[]), None, None);
    assert_ne!(unknown, optional);
    assert_ne!(unknown, switch_only);
}

#[test]
fn absent_off_control_cannot_be_guessed() {
    let mut wrong = vec![];
    for api in APIS {
        let m = binding(api, Some(&["high"]), None, None);
        if prepare(&m, Reasoning::Disabled).err() != Some(CallError::Unsupported) {
            wrong.push(api)
        }
    }
    assert_eq!(wrong, Vec::<&str>::new());
}

#[test]
fn absent_and_empty_efforts_survive_as_distinct_facts() {
    let unknown = binding(APIS[1], None, None, None);
    let optional = binding(APIS[1], Some(&[]), Some(false), None);
    assert_eq!(unknown.capabilities().declared_efforts(), None);
    assert_eq!(unknown.capabilities().reasoning_requirement(), None);
    assert_eq!(
        optional.capabilities().declared_efforts(),
        Some([].as_slice())
    );
    assert_eq!(optional.capabilities().reasoning_requirement(), Some(false));
    assert_eq!(
        unknown.capabilities().reasoning_required,
        optional.capabilities().reasoning_required
    );
    assert!(unknown.capabilities().reasoning_efforts.is_empty());
    let adapter = HttpAdapter::api_key(&unknown, "offline").unwrap();
    assert_eq!(
        adapter
            .prepare(Request {
                model: &optional,
                context: &Context::user("first"),
                generation: &Generation::default(),
                streaming: false,
                schema: None
            })
            .err(),
        Some(CallError::Authentication)
    );
}

#[test]
fn off_is_a_separate_decision_from_choosing_an_effort() {
    for api in APIS {
        let optional = binding(api, Some(&["low", "high"]), Some(false), Some("low"));
        assert_eq!(
            optional.resolve_reasoning(&Reasoning::Disabled),
            Ok(ResolvedReasoning::Disabled)
        );
        assert_eq!(
            optional.resolve_reasoning(&Reasoning::Effort("none".into())),
            Err(CallError::Unsupported)
        );
        assert_eq!(
            optional.resolve_reasoning(&Reasoning::Enabled),
            Ok(ResolvedReasoning::Enabled {
                effort: Some("low".into())
            })
        );
        let off = binding(api, Some(&["none", "high"]), None, Some("none"));
        assert_eq!(
            off.resolve_reasoning(&Reasoning::Default),
            Ok(ResolvedReasoning::Disabled)
        );
        let required = binding(api, Some(&["none", "high"]), Some(true), Some("high"));
        assert_eq!(
            required.resolve_reasoning(&Reasoning::Disabled),
            Err(CallError::Unsupported)
        );
        assert_eq!(
            required.resolve_reasoning(&Reasoning::Effort("none".into())),
            Err(CallError::Unsupported)
        );
    }
}

#[test]
fn only_respond_to_a_switch_when_the_protocol_can_represent_it() {
    for api in APIS {
        let m = binding(api, Some(&[]), Some(false), None);
        assert_eq!(
            m.resolve_reasoning(&Reasoning::Default),
            Ok(ResolvedReasoning::ProviderDefault)
        );
        assert_eq!(
            m.resolve_reasoning(&Reasoning::Enabled),
            Ok(ResolvedReasoning::Enabled { effort: None })
        );
        let result = prepare(&m, Reasoning::Enabled);
        if api == "anthropic-messages" {
            assert_eq!(result.unwrap()["thinking"]["type"], "adaptive");
        } else {
            assert_eq!(result.err(), Some(CallError::Unsupported));
        }
    }
}

struct Inspect;
#[async_trait::async_trait]
impl Adapter for Inspect {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        assert_eq!(r.generation.reasoning, Reasoning::Enabled);
        assert_eq!(
            r.model.resolve_reasoning(&r.generation.reasoning)?,
            ResolvedReasoning::Enabled {
                effort: Some("high".into())
            }
        );
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text("ok".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}
#[tokio::test]
async fn unknown_off_does_not_reach_extensions_and_known_strength_is_visible() {
    let m = binding(APIS[2], Some(&["high"]), None, None);
    let mut opts = CallOptions::with_adapter(Inspect);
    opts.generation.reasoning = Reasoning::Disabled;
    assert_eq!(
        complete(&m, Context::user("first"), opts.clone())
            .await
            .err(),
        Some(CallError::Unsupported)
    );
    opts.generation.reasoning = Reasoning::Enabled;
    assert_eq!(
        complete(&m, Context::user("next"), opts)
            .await
            .unwrap()
            .text,
        "ok"
    );
}

#[test]
fn native_off_and_a_separate_toggle_are_encoded_differently() {
    let c = Catalog::builtin().unwrap();
    let chat = c.resolve("deepseek/deepseek-v4-pro").unwrap();
    let off = prepare(chat, Reasoning::Disabled).unwrap();
    assert_eq!(off["thinking"]["type"], "disabled");
    assert!(off.get("reasoning_effort").is_none());
    let on = prepare(chat, Reasoning::Enabled).unwrap();
    assert_eq!(on["thinking"]["type"], "enabled");
    assert!(on.get("reasoning_effort").is_none());
    let specified = prepare(chat, Reasoning::Effort("high".into())).unwrap();
    assert_eq!(specified["reasoning_effort"], "high");
    let response = c.resolve("dashscope/qwen4-max").unwrap();
    assert_eq!(
        prepare(response, Reasoning::Disabled).unwrap()["reasoning"]["effort"],
        "none"
    );
    let toggle = c.resolve("minimax/MiniMax-M3").unwrap();
    assert_eq!(
        prepare(toggle, Reasoning::Enabled).unwrap()["thinking"]["type"],
        "adaptive"
    );
    assert_eq!(
        prepare(toggle, Reasoning::Disabled).unwrap()["thinking"]["type"],
        "disabled"
    );
    let required = c.resolve("moonshot/kimi-k3.1-pro").unwrap();
    assert_eq!(
        prepare(required, Reasoning::Disabled).err(),
        Some(CallError::Unsupported)
    );
}

#[test]
fn missing_null_and_unsupported_reasoning_are_not_coerced() {
    for key in ["reasoningRequired", "reasoningEfforts"] {
        let mut doc: Value = serde_json::from_str(include_str!("../data/lab.json")).unwrap();
        doc["bindings"][0]["capabilities"][key] = Value::Null;
        assert!(Catalog::from_json(&doc.to_string()).is_err());
    }
    let c = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let plain = c.resolve("lab/writer").unwrap();
    for r in [
        Reasoning::Disabled,
        Reasoning::Enabled,
        Reasoning::Effort("high".into()),
    ] {
        assert_eq!(plain.resolve_reasoning(&r), Err(CallError::Unsupported));
        assert_eq!(prepare(plain, r).err(), Some(CallError::Unsupported));
    }
}

#[test]
fn activation_does_not_invent_strength_from_list_order() {
    for levels in [["high", "low"], ["low", "high"]] {
        let model = binding(APIS[1], Some(&levels), None, None);
        assert_eq!(
            model.resolve_reasoning(&Reasoning::Enabled),
            Ok(ResolvedReasoning::Enabled { effort: None })
        );
        assert_eq!(
            prepare(&model, Reasoning::Enabled).err(),
            Some(CallError::Unsupported)
        );
        assert_eq!(
            prepare(&model, Reasoning::Effort("high".into())).unwrap()["reasoning"]["effort"],
            "high"
        );
    }
}

#[test]
fn switch_permission_does_not_authorize_an_undeclared_native_level() {
    for api in &APIS[..2] {
        let m = binding(api, Some(&["high"]), Some(false), None);
        assert_eq!(
            m.resolve_reasoning(&Reasoning::Disabled),
            Ok(ResolvedReasoning::Disabled)
        );
        assert_eq!(
            prepare(&m, Reasoning::Disabled).err(),
            Some(CallError::Unsupported)
        );
    }
}

#[test]
fn check_every_builtin_against_the_original_declarations() {
    let data: Value = serde_json::from_str(include_str!("../data/models.json")).unwrap();
    let catalog = Catalog::builtin().unwrap();
    assert_eq!(catalog.models().len(), 44);
    for m in catalog.models() {
        let id = m.id();
        let endpoint = &data["providers"][id.provider()]["endpoints"][id.endpoint()];
        let raw = &endpoint["models"][id.model()];
        let c = &raw["capabilities"];
        let required = c["reasoningRequired"].as_bool();
        let levels = c
            .get("reasoningEfforts")
            .map(|v| serde_json::from_value::<Vec<String>>(v.clone()).unwrap());
        assert_eq!(m.capabilities().reasoning_requirement(), required, "{id}");
        assert_eq!(
            m.capabilities().declared_efforts(),
            levels.as_deref(),
            "{id}"
        );
        let levels = levels.unwrap_or_default();
        let hint = |k: &str| raw["adapter"].get(k).unwrap_or(&endpoint["adapter"][k]);
        let chat_switch = matches!(
            hint("reasoningFormat").as_str(),
            Some("deepseek" | "moonshot")
        );
        let messages = m.protocol() == Protocol::AnthropicMessages;
        let none = levels.iter().any(|v| v == "none");
        let off =
            c["reasoning"] == true && required != Some(true) && (none || required == Some(false));
        assert_eq!(
            m.resolve_reasoning(&Reasoning::Disabled).is_ok(),
            off,
            "{id}"
        );
        let preview = prepare(m, Reasoning::Disabled);
        if off && (none || messages || chat_switch) {
            let body = preview.unwrap();
            if messages || chat_switch {
                assert_eq!(body["thinking"]["type"], "disabled", "{id}");
            } else {
                assert!(
                    body["reasoning_effort"] == "none" || body["reasoning"]["effort"] == "none",
                    "{id}"
                );
            }
        } else {
            assert_eq!(preview.err(), Some(CallError::Unsupported), "{id}");
        }
        let default = raw["defaults"]
            .get("reasoningEffort")
            .unwrap_or(&endpoint["defaults"]["reasoningEffort"])
            .as_str();
        let expected = match default {
            Some("none") => ResolvedReasoning::Disabled,
            Some(v) => ResolvedReasoning::Enabled {
                effort: Some(v.into()),
            },
            None => ResolvedReasoning::ProviderDefault,
        };
        assert_eq!(
            m.resolve_reasoning(&Reasoning::Default).unwrap(),
            expected,
            "{id}"
        );
        prepare(m, Reasoning::Default).unwrap();
        let enabled = prepare(m, Reasoning::Enabled);
        let active: Vec<_> = levels.iter().filter(|v| v.as_str() != "none").collect();
        let effort = default
            .filter(|v| *v != "none")
            .or(match active.as_slice() {
                [v] => Some(v.as_str()),
                _ => None,
            });
        if let Some(e) = effort {
            check_enabled(&enabled.unwrap(), m, e);
        } else if messages || chat_switch {
            assert_eq!(
                enabled.unwrap()["thinking"]["type"],
                if messages { "adaptive" } else { "enabled" },
                "{id}"
            );
        } else {
            assert_eq!(enabled.err(), Some(CallError::Unsupported), "{id}");
        }
        for name in &levels {
            let result = prepare(m, Reasoning::Effort(name.to_string()));
            if name == "none" {
                assert_eq!(result, prepare(m, Reasoning::Disabled), "{id}");
            } else {
                check_enabled(&result.unwrap(), m, name);
            }
        }
        assert_eq!(
            prepare(m, Reasoning::Effort("unknown".into())).err(),
            Some(CallError::Unsupported),
            "{id}"
        );
    }
}
fn check_enabled(body: &Value, m: &Model, level: &str) {
    let actual = match m.protocol() {
        Protocol::OpenAiResponses => &body["reasoning"]["effort"],
        Protocol::OpenAiCompletions => &body["reasoning_effort"],
        Protocol::AnthropicMessages => &body["output_config"]["effort"],
        _ => panic!("new protocol"),
    };
    assert_eq!(actual, level, "{}", m.id());
}

struct History(Option<&'static str>);
#[async_trait::async_trait]
impl Adapter for History {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        if let Some(expected) = self.0 {
            let Message::Assistant(reply) = &r.context.messages[1] else {
                panic!("missing reply")
            };
            assert_eq!(reply.reasoning, expected);
            assert_eq!(reply.text, "answer");
        }
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Reasoning("private".into())).await?;
        out.emit(Part::Text("answer".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}
#[tokio::test]
async fn presence_alone_changes_private_history_and_authentication_scope() {
    let m = binding(APIS[0], None, None, None);
    let mut ctx = Context::user("first");
    let reply = complete(&m, ctx.clone(), CallOptions::with_adapter(History(None)))
        .await
        .unwrap();
    ctx.messages.push(reply.into());
    ctx.messages.push(Message::User("follow up".into()));
    let adapter = HttpAdapter::api_key(&m, "offline").unwrap();
    for (other, expected) in [
        (binding(APIS[0], None, Some(false), None), ""),
        (binding(APIS[0], Some(&[]), None, None), ""),
        (binding(APIS[0], None, None, None), "private"),
    ] {
        assert_eq!(m.id(), other.id());
        assert_eq!(m.base_url(), other.base_url());
        complete(
            &other,
            ctx.clone(),
            CallOptions::with_adapter(History(Some(expected))),
        )
        .await
        .unwrap();
        let res = adapter.prepare(Request {
            model: &other,
            context: &ctx,
            generation: &Generation::default(),
            streaming: false,
            schema: None,
        });
        assert_eq!(
            res.err(),
            expected.is_empty().then_some(CallError::Authentication)
        );
    }
}
