use loushang::{
    ai::{self, Catalog, Context, Generation, Message, Prepared, Request},
    harness::model_input::{Error, Projection},
};
use serde_json::{Value, json};

fn model() -> ai::Model {
    Catalog::from_json(include_str!("../data/lab.json"))
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}
fn view<'a>(m: &'a ai::Model, c: &'a Context, g: &'a Generation) -> Request<'a> {
    Request {
        model: m,
        context: c,
        generation: g,
        streaming: true,
        schema: None,
    }
}
fn attempt<'a>(m: &'a ai::Model, body: &'a Value) -> Prepared<'a> {
    Prepared {
        model: m.id(),
        call_id: "synthetic-private",
        attempt: 1,
        body,
    }
}
fn capture(c: &Context, b: &Value) -> Result<Projection, Error> {
    let m = model();
    Projection::capture(view(&m, c, &Generation::default()), attempt(&m, b))
}
#[test]
fn attempt_identity_is_checked_and_debug_is_private() {
    let m = model();
    let c = Context::user("private");
    let g = Generation::default();
    let body = json!({"private-field":"not for logging"});
    let test = |id: &str, n: u16, m2: &ai::Model| {
        Projection::capture(
            view(&m, &c, &g),
            Prepared {
                model: m2.id(),
                attempt: n,
                call_id: id,
                body: &body,
            },
        )
    };
    let other = Catalog::from_json(include_str!("../data/route.json"))
        .unwrap()
        .models()
        .next()
        .unwrap()
        .clone();
    assert_eq!(test("x", 1, &other).unwrap_err(), Error::Identity);
    for bad in [
        "",
        "two words",
        "a\0b",
        "\u{2002}",
        "a\nb",
        &"x".repeat(129),
    ] {
        assert_eq!(test(bad, 1, &m).unwrap_err(), Error::Identity);
    }
    for n in [0, 4, u16::MAX] {
        assert_eq!(test("x", n, &m).unwrap_err(), Error::Identity);
    }
    let accepted = test(&"x".repeat(128), 3, &m).unwrap();
    let d = format!("{accepted:?}");
    assert!(!d.contains("private") && !d.contains("logging") && !d.contains("xxx"));
    let invalid = Generation {
        temperature: Some(f64::NAN),
        ..Default::default()
    };
    let bad = Projection::capture(view(&m, &c, &invalid), attempt(&m, &body)).unwrap_err();
    assert_eq!(bad, Error::Invalid);
    assert!(!bad.to_string().contains("private"));
}
#[test]
fn limits_apply_to_paths_and_the_aggregate_across_sections() {
    let m = model();
    let c = Context::user("x");
    let g = Generation::default();
    let nested = |n| (1..n).fold(Value::Null, |v, _| Value::Array(vec![v]));
    let at = nested(80);
    let over = nested(81);
    assert!(capture(&c, &at).is_ok());
    assert_eq!(capture(&c, &over).unwrap_err(), Error::Limit);
    let mut r = view(&m, &c, &g);
    r.schema = Some(&over);
    assert_eq!(
        Projection::capture(r, attempt(&m, &Value::Null)).unwrap_err(),
        Error::Limit
    );
    for (n, ok) in [(262142, true), (262143, false)] {
        let body = Value::Array(vec![Value::Null; n]);
        let mut r = view(&m, &c, &g);
        r.schema = Some(&Value::Null);
        let result = Projection::capture(r, attempt(&m, &body));
        if ok {
            assert!(result.is_ok());
        } else {
            assert_eq!(result.unwrap_err(), Error::Limit);
        }
    }
}
#[test]
fn series_boundaries_and_hash_independence() {
    let mut c = Context {
        messages: vec![Message::User("a".into()); 8192],
        ..Default::default()
    };
    let one = capture(&c, &json!(1)).unwrap();
    let two = capture(&c, &json!(2)).unwrap();
    assert_eq!(one.logical_digest(), two.logical_digest());
    assert_ne!(one.prepared_digest(), two.prepared_digest());
    c.messages[0] = Message::User("b".into());
    let altered = capture(&c, &json!(1)).unwrap();
    assert_ne!(one.logical_digest(), altered.logical_digest());
    assert_eq!(one.prepared_digest(), altered.prepared_digest());
    c.messages.push(Message::User("a".into()));
    assert_eq!(capture(&c, &Value::Null).unwrap_err(), Error::Limit);
}
#[test]
fn encoded_size_limits_count_json_wrappers_and_escapes() {
    const LIMIT: usize = 32 * 1024 * 1024;
    let mut c = Context::user("x");
    for bytes in [LIMIT - 2, LIMIT - 1] {
        let result = capture(&c, &Value::String("a".repeat(bytes)));
        if bytes == LIMIT - 2 {
            assert_eq!(result.unwrap().prepared().len(), LIMIT);
        } else {
            assert_eq!(result.unwrap_err(), Error::Limit);
        }
    }
    c.system = Some(String::new());
    let head = capture(&c, &Value::Null).unwrap().logical().len();
    c.system = Some("b".repeat(LIMIT - head));
    assert_eq!(capture(&c, &Value::Null).unwrap().logical().len(), LIMIT);
    c.system.as_mut().unwrap().push('\n');
    assert_eq!(capture(&c, &Value::Null).unwrap_err(), Error::Limit);
}

#[test]
fn identity_precedes_shape_errors() {
    let m = model();
    let c = Context::user("input");
    let body = (0..80).fold(Value::Null, |v, _| Value::Array(vec![v]));
    let mut p = attempt(&m, &body);
    p.attempt = 4;
    assert_eq!(
        Projection::capture(view(&m, &c, &Generation::default()), p).unwrap_err(),
        Error::Identity
    );
}
