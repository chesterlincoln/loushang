//! 只考察准备证据。所有路径（包括 Confirmed）均没有传输端。
#[path = "work_support/mod.rs"]
mod support;

use loushang::{
    harness::model_input::{
        Projection,
        archive::Checkpoint,
        journal::{Journal, Readback, inspect},
    },
    production::handoff::{
        Book, Sample,
        Status::{Confirmed, IntentOnly, Visible},
    },
};
use std::{
    fs::{File, Permissions},
    os::unix::fs::PermissionsExt,
};
use support::{accepted, input, sample};

// 先单独保留写者的回执，再从零检查点检查可见链，不能拿 observed 充当确认。
fn record(source: [u8; 32], write: impl FnOnce(&mut Journal)) -> (Checkpoint, Readback) {
    let roots = [(); 2].map(|_| {
        tempfile::Builder::new()
            .permissions(Permissions::from_mode(0o700))
            .tempdir()
            .unwrap()
    });
    let [data, control] = roots.each_ref().map(|dir| File::open(dir.path()).unwrap());
    let mut log = Journal::create(source, &data, &control).unwrap();
    let zero = log.confirmed();
    write(&mut log);
    let at = log.confirmed();
    drop(log);
    let read = inspect(source, zero, &data, &control).unwrap();
    assert_eq!(read.observed(), at);
    drop((data, control));
    for root in roots {
        root.close().unwrap();
    }
    (at, read)
}

fn prepare(book: &mut Book, log: &mut Journal, sample: &Sample, request: &Projection) {
    book.intent(sample, log.confirmed(), request).unwrap();
    let at = log.append(sample.site.id(), request).unwrap();
    book.confirm(sample.site, at, request).unwrap();
}

#[test]
fn all_referenced_branches_are_required_even_before_the_first_append() {
    let mut book = Book::new(&accepted()).unwrap();
    assert!(book.audit(&[]).unwrap().is_empty());
    let a = sample(2, 11);
    let b = sample(1, 22);
    let (_, first) = record(a.source, |log| {
        prepare(&mut book, log, &a, &input("draft", 1, "same", "same"));
    });
    let left = (a.source, &first);
    assert_eq!(book.audit(&[left]).unwrap(), [Confirmed]);

    let (_, empty) = record(b.source, |log| {
        book.intent(&b, log.confirmed(), &input("check", 1, "same", "same"))
            .unwrap();
    });
    let right = (b.source, &empty);
    let (_, unrelated) = record([3; 32], |_| {});
    let original = book.freeze().unwrap();
    assert_eq!(book.audit(&[right, left]).unwrap(), [Confirmed, IntentOnly]);
    assert!(book.audit(&[left]).is_err());
    assert!(book.audit(&[right]).is_err());
    assert!(book.audit(&[left, left]).is_err());
    assert!(book.audit(&[left, right, right]).is_err());
    assert!(book.audit(&[left, right, ([3; 32], &unrelated)]).is_err());
    assert!(book.audit(&[left, (b.source, &unrelated)]).is_err());
    assert!(
        book.audit(&[(a.source, &empty), (b.source, &first)])
            .is_err()
    );
    assert_eq!(book.audit(&[left, right]).unwrap(), [Confirmed, IntentOnly]);
    assert!(book.freeze().unwrap().bytes == original.bytes);
}

#[test]
fn retry_visibility_does_not_confirm_it_or_allow_losing_an_earlier_attempt() {
    let work = accepted();
    let mut book = Book::new(&work).unwrap();
    let s = sample(1, 11);
    let first = input("draft", 1, "notes", "v1");
    let retry = input("draft", 2, "notes", "v2");
    let (at, both) = record(s.source, |log| {
        prepare(&mut book, log, &s, &first);
        book.intent(&s, log.confirmed(), &retry).unwrap();
        log.append(s.site.id(), &retry).unwrap();
    });
    let frame = book.freeze().unwrap();
    let recovered = Book::restore(&work, frame.seal, &frame.bytes).unwrap();
    let full = [(s.source, &both)];
    assert_eq!(recovered.audit(&full).unwrap(), [Confirmed, Visible]);
    assert_eq!(recovered.attempts()[1].confirmed(), None);
    assert!(recovered.freeze().unwrap().bytes == frame.bytes);

    // 故障注入。不同副本只保留原链前缀，甚至丢失已确认的第一次准备。
    let (_, prefix) = record(s.source, |log| {
        log.append(s.site.id(), &first).unwrap();
    });
    let (_, zero) = record(s.source, |_| {});
    let (_, new_call) = record(s.source, |log| {
        log.append(s.site.id(), &first).unwrap();
        log.append([12; 32], &input("other", 1, "notes", "v2"))
            .unwrap();
    });
    let shorter = [(s.source, &prefix)];
    assert_eq!(recovered.audit(&shorter).unwrap(), [Confirmed, IntentOnly]);
    assert!(recovered.audit(&[(s.source, &zero)]).is_err());
    assert!(recovered.audit(&[(s.source, &new_call)]).is_err());

    // 模拟原宿主在正常写入路径上保存独立回执。核实方没有写入依据。
    book.confirm(s.site, at, &retry).unwrap();
    assert_eq!(book.audit(&full).unwrap(), [Confirmed, Confirmed]);
    assert!(book.audit(&shorter).is_err());
    assert_eq!(recovered.audit(&full).unwrap(), [Confirmed, Visible]);
}

#[test]
fn reject_same_length_replacements_and_unregistered_tail() {
    let mut book = Book::new(&accepted()).unwrap();
    let s = sample(1, 11);
    let original = input("draft", 1, "notes", "v1");
    let (at, valid) = record(s.source, |log| {
        book.intent(&s, log.confirmed(), &original).unwrap();
        log.append(s.site.id(), &original).unwrap();
    });
    let only = [(s.source, &valid)];
    assert_eq!(book.audit(&only).unwrap(), [Visible]);

    // 各副本均为独立合法的 Journal。一次只改采样、调用、逻辑输入或准备体之一。
    let site = s.site.id();
    let replacements = [
        ([12; 32], input("draft", 1, "notes", "v1")),
        (site, input("other", 1, "notes", "v1")),
        (site, input("draft", 1, "lines", "v1")),
        (site, input("draft", 1, "notes", "v2")),
    ]
    .map(|(id, request)| {
        let (changed, read) = record(s.source, |log| {
            log.append(id, &request).unwrap();
        });
        assert_eq!(changed.count, at.count);
        assert_ne!(changed.seal, at.seal);
        read
    });
    let (_, extra) = record(s.source, |log| {
        log.append(site, &original).unwrap();
        log.append(site, &input("draft", 2, "notes", "v2")).unwrap();
    });
    let reject_alternatives = |candidate: &Book| {
        for other in replacements.iter().chain([&extra]) {
            assert!(candidate.audit(&[(s.source, other)]).is_err());
        }
    };
    reject_alternatives(&book);
    book.confirm(s.site, at, &original).unwrap();
    reject_alternatives(&book);
    assert_eq!(book.audit(&only).unwrap(), [Confirmed]);
}

#[test]
fn matching_input_and_count_cannot_validate_a_false_receipt() {
    let work = accepted();
    let mut book = Book::new(&work).unwrap();
    let s = sample(1, 11);
    let request = input("draft", 1, "notes", "v1");
    let (mut false_receipt, valid) = record(s.source, |log| {
        book.intent(&s, log.confirmed(), &request).unwrap();
        log.append(s.site.id(), &request).unwrap();
    });
    // 模拟宿主交错回执。confirm 只登记声明，回读时才能核对原链。
    false_receipt.seal[0] ^= 1;
    book.confirm(s.site, false_receipt, &request).unwrap();
    let frame = book.freeze().unwrap();
    let reopened = Book::restore(&work, frame.seal, &frame.bytes).unwrap();
    assert!(reopened.audit(&[(s.source, &valid)]).is_err());
    assert!(reopened.freeze().unwrap().bytes == frame.bytes);
}
