//! A single object becomes an equivalent positional list. No required field is missing.
use loushang::ai::*;
use serde_json::{Value, json};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::{sync::Notify, time::timeout};

const LAB: &str = include_str!("../data/lab.json");
const ID: &str = "deepseek:openai-completions:deepseek-v4-pro";

fn load(text: &str) -> [Result<Catalog, CatalogError>; 4] {
    [
        Catalog::from_json(text),
        Catalog::builtin().unwrap().with_json(text),
        CatalogLayers {
            user: &[text],
            project: &[LAB],
        }
        .build(),
        CatalogLayers {
            user: &[LAB],
            project: &[text],
        }
        .build(),
    ]
}

fn declaration() -> Value {
    let mut doc: Value = serde_json::from_str(LAB).unwrap();
    let b = &mut doc["bindings"][0];
    b["region"] = json!("west");
    b["lane"] = json!("fast");
    b["upstreamId"] = json!("original");
    b["defaults"] = json!({});
    b["pricing"] =
        json!({"currency":"USD","input":1,"output":2,"cacheRead":null,"cacheWrite":null});
    let caps = &mut b["capabilities"];
    caps["maxTokens"] = Value::Null;
    caps["reasoningRequired"] = json!(false);
    caps["reasoningEfforts"] = json!([]);
    caps["providerCompaction"] = Value::Null;
    doc
}

#[test]
fn every_named_object_rejects_equivalent_sequences_at_the_original_row() {
    let valid = declaration();
    for result in load(&valid.to_string()) {
        assert!(result.is_ok(), "{:?}", result.err());
    }
    let b = &valid["bindings"][0];
    let mut errors = Vec::new();
    for (pointer, sequence) in [
        ("", json!([valid["bindings"]])),
        (
            "/bindings/0",
            json!([
                b["id"],
                b["baseUrl"],
                "west",
                "fast",
                b["displayName"],
                b["protocol"],
                b["capabilities"],
                "original",
                b["pricing"],
                {}
            ]),
        ),
        (
            "/bindings/0/capabilities",
            json!([
                8192,
                null,
                true,
                true,
                ["text"],
                ["text"],
                false,
                false,
                [],
                false,
                false,
                true,
                null
            ]),
        ),
        ("/bindings/0/defaults", json!([])),
        ("/bindings/0/pricing", json!(["USD", 1, 2, null, null])),
    ] {
        let mut draft = valid.clone();
        *draft.pointer_mut(pointer).unwrap() = json!("replace-here");
        let text = draft
            .to_string()
            .replace("\"replace-here\"", &format!("\n\n    {sequence}"));
        for (path, result) in load(&text).into_iter().enumerate() {
            let result = result.err();
            if !matches!(
                result,
                Some(CatalogError::InvalidData { line: 3, column: 4 })
            ) {
                errors.push((pointer, path, result));
            }
        }
    }
    assert!(
        errors.is_empty(),
        "path 0..3: standalone, append, user, project. None means accepted. {errors:?}"
    );
}

#[test]
fn raw_keys_and_byte_positions_survive_decoding_without_echoing_input() {
    // The marker follows the offending key, or immediately precedes a wrong value.
    for field in [
        r#""defaults":{"maxTokens":2,"maxOutputTokens"|:3}"#,
        r#""defaults":{"temperature":1,"t\u0065mperature"|:2}"#,
        r#""DONT_ECHO"|:42"#,
        r#""defaults":{"unknown"|:"DONT_ECHO"}"#,
        r#""defaults":|[]"#,
    ] {
        for name in ["作家 DONT_ECHO", "B DONT_ECHO"] {
            let annotated = LAB.replace(
                r#""displayName": "Writer","#,
                &format!("\n  \"displayName\":\"{name}\",{field},\n"),
            );
            let (before, after) = annotated.split_once('|').unwrap();
            let line = before.lines().count();
            let column = before.lines().last().unwrap().len();
            for result in load(&format!("{before}{after}")) {
                let error = result.unwrap_err();
                assert_eq!(error, CatalogError::InvalidData { line, column });
                assert!(!format!("{error:?} {error}").contains("DONT_ECHO"));
            }
        }
    }
}

#[test]
fn multiple_lines_and_repeated_root_keys_are_checked_on_the_raw_text() {
    let binding = &declaration()["bindings"][0];
    let first = format!(r#"{{"bindings":[{binding}],"#);
    let duplicate = format!("{first}\n  \"b\\u0069ndings\":[{binding}]}}");
    for input in load(&duplicate) {
        assert_eq!(
            input.unwrap_err(),
            CatalogError::InvalidData {
                line: 2,
                column: 17
            }
        );
    }
    for input in load("\n[\n  []\n]") {
        assert_eq!(
            input.unwrap_err(),
            CatalogError::InvalidData { line: 2, column: 0 }
        );
    }
    let list_is_required = format!(r#"{{"bindings":{binding}}}"#);
    for input in load(&list_is_required) {
        assert!(matches!(input,Err(CatalogError::InvalidData{line:1,column}) if column>0));
    }
}

#[test]
fn a_valid_list_is_distinct_from_bad_content_and_conflicts() {
    let mut doc = declaration();
    doc["bindings"][0]["defaults"] = json!({"maxTokens":100});
    for result in load(&doc.to_string()) {
        result.unwrap();
    }
    doc["bindings"][0]["pricing"]["input"] = json!(-1);
    for result in load(&doc.to_string()) {
        assert_eq!(result.unwrap_err(), CatalogError::InvalidCatalog);
    }
    let a = Catalog::from_json(LAB).unwrap();
    assert_eq!(
        a.with_json(LAB).unwrap_err(),
        CatalogError::Duplicate("lab:west:writer".parse().unwrap())
    );
    assert_eq!(
        a.with_json(
            &LAB.replace("writer", "other")
                .replace("inference.", "other.")
        )
        .unwrap_err(),
        CatalogError::EndpointConflict
    );
}

// Wait for send to start before refreshing. No socket, timer race or detached send.
#[derive(Clone, Default)]
struct Paused {
    sending: Arc<Notify>,
    resume: Arc<Notify>,
    calls: Arc<AtomicUsize>,
}

#[async_trait::async_trait]
impl Adapter for Paused {
    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        assert_eq!(request.model.source(), ModelSource::Project);
        Ok(json!(request.model.base_url()))
    }
    async fn send(&self, prepared: &Value, out: &Output) -> Result<(), CallError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.sending.notify_one();
        self.resume.notified().await;
        out.emit(Part::Text(prepared.as_str().unwrap().to_owned()))
            .await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::test]
async fn failed_candidate_preserves_routes_while_sending_until_explicit_removal() {
    let personal = LAB.replace("lab:west:writer", ID);
    let project = personal.replace("inference.", "project.");
    let user = CatalogLayers {
        user: &[&personal],
        project: &[],
    };
    let original = CatalogLayers {
        project: &[&project],
        ..user
    }
    .build()
    .unwrap();
    let selected = original.resolve(ID).unwrap().clone();
    assert_eq!(selected.source(), ModelSource::Project);
    assert_eq!(selected.authentication(), &Authentication::Explicit);
    let adapter = Paused::default();
    let pending = stream(
        &selected,
        Context::user("start"),
        CallOptions::with_adapter(adapter.clone()),
    )
    .await
    .unwrap();
    timeout(Duration::from_secs(5), adapter.sending.notified())
        .await
        .unwrap();

    let moved = project.replace("project.", "moved.");
    let bad = moved.replace("\"displayName\":", "\"defaults\":[],\"displayName\":");
    let mut active = original.clone();
    let extras = LAB.replace("writer", "editor");
    let candidate = CatalogLayers {
        project: &[&extras, &bad],
        ..user
    }
    .build();
    match candidate {
        Ok(next) => active = next,
        Err(CatalogError::InvalidData { line: 6, column }) if column > 0 => {}
        Err(other) => panic!("wrong classification {other:?}"),
    }
    assert!(active.models().eq(original.models()));
    assert_eq!(active.get(selected.id()).unwrap(), &selected);
    assert_eq!(
        active.resolve("lab/editor").unwrap_err(),
        CatalogError::NotFound
    );

    let old = HttpAdapter::api_key(&selected, "offline").unwrap();
    for (removed, source) in [
        (user.build().unwrap(), ModelSource::User),
        (
            CatalogLayers::default().build().unwrap(),
            ModelSource::Builtin,
        ),
    ] {
        active = removed;
        let next = active.get(selected.id()).unwrap();
        assert_eq!(next.source(), source);
        assert_ne!(next.base_url(), selected.base_url());
        assert_eq!(
            old.prepare(Request {
                model: next,
                context: &Context::user("again"),
                generation: &Generation::default(),
                streaming: false,
                schema: None
            }),
            Err(CallError::Authentication)
        );
    }
    adapter.resume.notify_one();
    let reply = timeout(Duration::from_secs(5), pending.finish())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(reply.origin(), (selected.id(), selected.protocol()));
    assert_eq!(reply.text, "https://project.example.org/v1");
    assert_eq!(adapter.calls.load(Ordering::SeqCst), 1);
}

#[test]
fn a_late_bad_record_prevents_publishing_any_part_of_the_document() {
    let mut batch = declaration();
    let mut second = batch["bindings"][0].clone();
    second["id"] = json!("lab:west:editor");
    batch["bindings"].as_array_mut().unwrap().push(second);
    let original = Catalog::builtin().unwrap();
    let both = original.with_json(&batch.to_string()).unwrap();
    assert_eq!(both.models().len(), original.models().len() + 2);
    batch["bindings"][1]["defaults"] = json!([]);
    for result in load(&batch.to_string()) {
        assert!(matches!(result,Err(CatalogError::InvalidData{line:1,column}) if column>0));
    }
    assert_eq!(
        original.resolve("lab/writer").unwrap_err(),
        CatalogError::NotFound
    );
    assert_eq!(
        original.resolve("lab/editor").unwrap_err(),
        CatalogError::NotFound
    );
}

#[test]
fn successive_appends_keep_explicit_and_layered_endpoints_separate() {
    let user = LAB.replace(":west:", ":east:");
    let project = user.replace("inference.", "elsewhere.");
    let current = CatalogLayers {
        user: &[&user],
        project: &[&project],
    }
    .build()
    .unwrap();
    let first = current.with_json(LAB).unwrap();
    let second = first.with_json(&LAB.replace("writer", "editor")).unwrap();
    assert_eq!(
        second.resolve("lab:west:editor").unwrap().source(),
        ModelSource::Explicit
    );
    assert_eq!(
        second.resolve("lab:east:writer").unwrap().source(),
        ModelSource::Project
    );
    for invalid in [
        project.replace("writer", "new"),
        LAB.replace("writer", "new").replace("inference.", "new."),
    ] {
        assert_eq!(
            second.with_json(&invalid).unwrap_err(),
            CatalogError::EndpointConflict
        );
    }
    assert!(first.resolve("lab:west:editor").is_err());
}
