//! 只测登记、反查与冻结容量。合成回执不能作为准备日志的核实证据。
#[path = "work_support/mod.rs"]
mod support;

use loushang::{
    ai,
    harness::model_input::{
        Projection,
        archive::{Archive, Checkpoint},
        gate::Site,
    },
    production::handoff::{Book, Error, Sample, owner},
};
use serde_json::json;
use support::{accepted, input, sample};

#[test]
fn a_new_site_and_call_cannot_reuse_an_earlier_reply_on_the_same_source() {
    let mut book = Book::new(&accepted()).unwrap();
    let first = sample(1, 1);
    let mut log = Archive::new(first.source).unwrap();
    for (s, call) in [(&first, "one"), (&sample(1, 2), "two")] {
        let p = input(call, 1, "title", "draft");
        book.intent(s, log.checkpoint(), &p).unwrap();
        let at = log.append(s.site.id(), &p).unwrap();
        book.confirm(s.site, at, &p).unwrap();
    }

    let next = sample(1, 3);
    let reused = Sample {
        reply: first.reply,
        ..next.clone()
    };
    let p = input("three", 1, "title", "draft");
    let original = book.freeze().unwrap();
    assert_eq!(
        book.intent(&reused, log.checkpoint(), &p),
        Err(Error::Conflict)
    );
    assert!(book.freeze().unwrap().bytes == original.bytes);
    book.intent(&next, log.checkpoint(), &p).unwrap();
}

#[test]
fn owner_accepts_256_distinct_books_but_refuses_a_257th_even_after_a_match() {
    let mut books: Vec<_> = (0..257).map(|_| Book::new(&accepted()).unwrap()).collect();
    let s = sample(1, 1);
    let start = Archive::new(s.source).unwrap().checkpoint();
    books[255]
        .intent(&s, start, &input("one", 1, "title", "draft"))
        .unwrap();
    let candidates: Vec<_> = books.iter().collect();
    let found = owner(&candidates[..256], s.source, s.site).unwrap();
    assert_eq!(found.accepted(), books[255].accepted());
    assert!(matches!(
        owner(&candidates, s.source, s.site),
        Err(Error::Capacity)
    ));
}

fn fill(book: &mut Book) -> Checkpoint {
    let catalog = ai::Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    let context = ai::Context::user("title");
    let generation = ai::Generation::default();
    let mut s = sample(1, 1);
    let mut at = Archive::new(s.source).unwrap().checkpoint();
    for count in 1_u32..=4096 {
        let p = Projection::capture(
            ai::Request {
                model,
                context: &context,
                generation: &generation,
                streaming: false,
                schema: None,
            },
            ai::Prepared {
                model: model.id(),
                call_id: &format!("call-{count}"),
                attempt: 1,
                body: &json!({"draft": count}),
            },
        )
        .unwrap();
        // 模拟唯一采样号与连续的确认位置，不构建 4096 个真实归档批次。
        let mut id = [0; 32];
        id[..4].copy_from_slice(&count.to_be_bytes());
        s.site = Site::new(id).unwrap();
        s.begin = u64::from(count) * 3;
        s.reply = serde_json::from_value(json!({
            "format": 1,
            "prefix": {"format": 1, "through": s.begin, "digest": at.seal},
            "operation": format!("1da22b00-9cd6-45ff-a36a-{count:012x}")
        }))
        .unwrap();
        book.intent(&s, at, &p).unwrap();
        at = Checkpoint {
            count,
            seal: p.prepared_digest(),
        };
        book.confirm(s.site, at, &p).unwrap();
    }
    at
}

#[test]
fn a_full_book_reopens_and_rejects_attempt_4097_even_on_an_empty_source() {
    let work = accepted();
    let mut book = Book::new(&work).unwrap();
    let last = fill(&mut book);
    let frame = book.freeze().unwrap();
    let other = sample(2, 2);
    let start = Archive::new(other.source).unwrap().checkpoint();
    let p = input("call-4097", 1, "title", "next");
    assert_eq!(book.intent(&other, start, &p), Err(Error::Capacity));
    assert_eq!(book.attempts().len(), 4096);
    drop(book);

    let mut restored = Book::restore(&work, frame.seal, &frame.bytes).unwrap();
    assert_eq!(restored.attempts().len(), 4096);
    assert_eq!(restored.attempts()[4095].confirmed(), Some(last));
    assert_eq!(restored.intent(&other, start, &p), Err(Error::Capacity));
    assert!(restored.freeze().unwrap().bytes == frame.bytes);
}
