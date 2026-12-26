use loushang::{
    ai::*,
    harness::model_input::{Projection, archive::Archive},
};
use serde_json::json;

// The location of the same large string shifts in both representations. A
// preceding escaped quote must not reverse string-boundary recognition.
#[test]
fn changing_escaped_prefix_does_not_force_a_new_copy_of_each_large_string() {
    let catalog = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    let long = (0..100_000)
        .map(|n| format!("row{n}\t"))
        .collect::<String>();
    let mut path = Archive::new([2; 32]).unwrap();
    let mut bytes = 0;
    let mut entries = vec![];
    for n in 1..=6u8 {
        let user = format!("{}: \"{}", n, "x".repeat(n as usize));
        let mut c = Context::user(user.clone());
        c.messages.push(Message::User(long.clone()));
        let body = json!([user, long]);
        let p = Projection::capture(
            Request {
                model,
                context: &c,
                generation: &Generation::default(),
                schema: None,
                streaming: false,
            },
            Prepared {
                model: model.id(),
                call_id: &format!("retained-{n}"),
                attempt: 1,
                body: &body,
            },
        )
        .unwrap();
        let at = path.append([n; 32], &p).unwrap();
        bytes += path.batch(at).unwrap().len();
        entries.push((at, p));
    }
    let all = entries.iter().map(|(at, _)| path.batch(*at).unwrap());
    let cold = Archive::restore([2; 32], path.checkpoint(), all).unwrap();
    for (at, p) in entries.into_iter().rev() {
        let s = cold.read(at).unwrap();
        assert_eq!(p.logical(), s.input().logical());
        assert_eq!(p.prepared(), s.input().prepared());
    }
    eprintln!("six batches {bytes} versus unescaped source {}", long.len());
    assert!(bytes < 2 * long.len());
}

#[test]
fn appended_short_messages_reuse_the_stable_prefix() {
    let catalog = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    let mut path = Archive::new([3; 32]).unwrap();
    let mut c = Context::user("lookup");
    let mut stored = 0;
    let mut expanded = 0;
    for i in 1..=96u8 {
        c.messages.push(Message::User(format!(
            "measurement-{i} {}",
            "a".repeat(2048)
        )));
        let projection = Projection::capture(
            Request {
                model,
                context: &c,
                generation: &Generation::default(),
                schema: None,
                streaming: true,
            },
            Prepared {
                model: model.id(),
                call_id: &format!("short-{i}"),
                attempt: 1,
                body: &serde_json::Value::Null,
            },
        )
        .unwrap();
        let at = path.append([i; 32], &projection).unwrap();
        stored += path.batch(at).unwrap().len();
        expanded += projection.logical().len();
    }
    eprintln!("96 short appends {stored}, full logical {expanded}");
    assert!(stored < expanded / 5);
}
