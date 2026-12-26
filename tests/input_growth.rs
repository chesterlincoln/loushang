use base64::{Engine, engine::general_purpose::STANDARD};
use loushang::{
    ai::{Catalog, Content, Context, Generation, Message, Prepared, Request},
    harness::model_input::{
        Projection,
        archive::{Archive, Error},
    },
};
use serde_json::{Value, json};

fn pair(context: &Context, body: &Value, call: &str, attempt: u16) -> Projection {
    let catalog = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    Projection::capture(
        Request {
            model,
            context,
            generation: &Generation::default(),
            streaming: true,
            schema: None,
        },
        Prepared {
            model: model.id(),
            call_id: call,
            attempt,
            body,
        },
    )
    .unwrap()
}

#[test]
fn retained_large_media_is_shared_across_surfaces_and_attempts() {
    let raw: Vec<u8> = (0..280_000u32).flat_map(u32::to_le_bytes).collect();
    let encoded = STANDARD.encode(&raw);
    let size = encoded.len();
    let mut c = Context::user("Inspect the reference");
    c.messages.push(Message::UserContent(vec![Content::Image {
        media_type: "image/png".into(),
        bytes: raw,
    }]));
    let mut body = json!({"image":encoded,"measurements":[]});
    let mut path = Archive::new([73; 32]).unwrap();
    let mut expected = vec![];
    let mut stored = 0;
    for i in 1..=16 {
        let text = format!("Measured height {i}");
        c.messages.push(Message::User(text.clone()));
        body["measurements"]
            .as_array_mut()
            .unwrap()
            .push(json!(text));
        let id = format!("check-{i}");
        for attempt in 1..=if i == 1 { 2 } else { 1 } {
            let p = pair(&c, &body, &id, attempt);
            let at = path.append([i; 32], &p).unwrap();
            let bytes = path.batch(at).unwrap().len();
            if attempt == 2 {
                assert!(bytes < 1024);
            }
            stored += bytes;
            expected.push((at, p.logical_digest(), p.prepared_digest()));
        }
    }
    eprintln!("image bytes {size}, 17 batches {stored}");
    assert!(stored < 2 * size);
    let batches = expected.iter().map(|(at, _, _)| path.batch(*at).unwrap());
    let cold = Archive::restore([73; 32], path.checkpoint(), batches).unwrap();
    for (at, logical, prepared) in expected.into_iter().rev() {
        let snapshot = cold.read(at).unwrap();
        assert_eq!(snapshot.input().logical_digest(), logical);
        assert_eq!(snapshot.input().prepared_digest(), prepared);
    }
}

#[test]
fn changing_text_is_not_repeated_with_each_turn() {
    let mut path = Archive::new([12; 32]).unwrap();
    let mut c = Context::user("start");
    let mut stored = 0;
    let mut full = 0;
    for i in 1..=64u8 {
        let message = (0..768).map(|j| format!("file {i} line {j}\n")).collect();
        c.messages.push(Message::User(message));
        let p = pair(&c, &Value::Null, &format!("line-{i}"), 1);
        full += p.logical().len();
        let at = path.append([i; 32], &p).unwrap();
        stored += path.batch(at).unwrap().len();
    }
    eprintln!("64 batches total {stored}, full logical {full}");
    assert!(stored < full / 4);
}

#[test]
fn count_budget_stops_before_modifying_the_tip() {
    let mut path = Archive::new([1; 32]).unwrap();
    let c = Context::user("sample");
    for n in 1..=4097u32 {
        let p = pair(&c, &Value::Null, &n.to_string(), 1);
        let mut site = [1; 32];
        site[..4].copy_from_slice(&n.to_le_bytes());
        let before = path.checkpoint();
        let result = path.append(site, &p);
        if n <= 4096 {
            assert_eq!(result.unwrap().count, n);
        } else {
            assert_eq!(result, Err(Error::Limit));
            assert_eq!(path.checkpoint(), before);
        }
    }
}
