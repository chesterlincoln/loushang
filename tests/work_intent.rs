//! HR23。只用合成采样和公开的内存 Archive 生成检查点。
//! 临时文件仅验证原件能重开，seal 由测试宿主独立保管。
#[path = "work_support/mod.rs"]
mod support;

use loushang::harness::model_input::{
    Projection,
    archive::{Archive, Checkpoint},
};
use loushang::harnesswork::{Event, Ledger, Link, Source, rebuild::Readback};
use loushang::production::handoff::{Book, Error, Sample};
use std::{fs, os::unix::fs::PermissionsExt};
use support::{accepted, input, sample};

const PROMPT: &str = "logical-private-marker";
const BODY: &str = "prepared-private-marker";

fn first(call: &str) -> Projection {
    input(call, 1, PROMPT, BODY)
}

fn archive(sample: &Sample) -> Archive {
    Archive::new(sample.source).unwrap()
}

fn record(book: &mut Book, log: &mut Archive, sample: &Sample, input: &Projection) -> Checkpoint {
    book.intent(sample, log.checkpoint(), input).unwrap();
    let at = log.append(sample.site.id(), input).unwrap();
    book.confirm(sample.site, at, input).unwrap();
    at
}

#[track_caller]
fn rejected(book: &mut Book, change: impl FnOnce(&mut Book) -> Result<(), Error>) {
    let before = book.freeze().unwrap();
    let error = change(book).unwrap_err();
    let diagnostic = format!("{error} {error:?}");
    assert!(!diagnostic.contains(PROMPT) && !diagnostic.contains(BODY));
    let after = book.freeze().unwrap();
    assert_eq!(before.seal, after.seal);
    assert!(before.bytes == after.bytes);
}

fn reopen(book: Book, work: &Readback) -> Book {
    let dir = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let path = dir.path().join("book");
    let frame = book.freeze().unwrap();
    for marker in [PROMPT, BODY] {
        assert!(
            !frame
                .bytes
                .windows(marker.len())
                .any(|w| w == marker.as_bytes())
        );
    }
    fs::write(&path, frame.bytes).unwrap();
    drop(book);
    let restored = Book::restore(work, frame.seal, &fs::read(path).unwrap()).unwrap();
    assert_eq!(restored.accepted(), work.mark());
    assert_eq!(restored.freeze().unwrap().seal, frame.seal);
    dir.close().unwrap();
    restored
}

#[test]
fn only_the_pending_preparation_can_be_confirmed_even_after_reopen() {
    let work = accepted();
    let s = sample(1, 11);
    let other = sample(2, 12);
    let mut log = archive(&s);
    let before = log.checkpoint();
    let p = first("alpha");
    let mut book = Book::new(&work).unwrap();
    assert!(book.attempts().is_empty());
    rejected(&mut book, |b| b.confirm(s.site, before, &p));
    book.intent(&s, before, &p).unwrap();
    let mut book = reopen(book, &work);
    let pending = book.by_site(s.source, s.site).next().unwrap();
    assert_eq!(pending.confirmed(), None);
    assert_eq!(pending.before(), before);
    assert!(pending.sample() == &s);

    let at = log.append(s.site.id(), &p).unwrap();
    rejected(&mut book, |b| b.intent(&s, before, &p));
    rejected(&mut book, |b| {
        b.intent(&s, at, &input("alpha", 2, PROMPT, BODY))
    });
    rejected(&mut book, |b| {
        b.intent(&other, archive(&other).checkpoint(), &first("beta"))
    });
    rejected(&mut book, |b| b.confirm(other.site, at, &p));
    rejected(&mut book, |b| b.confirm(s.site, before, &p));
    rejected(&mut book, |b| {
        b.confirm(s.site, Checkpoint { count: 2, ..at }, &p)
    });
    for wrong in [
        first("beta"),
        input("alpha", 2, PROMPT, BODY),
        input("alpha", 1, "changed", BODY),
        input("alpha", 1, PROMPT, "changed"),
    ] {
        rejected(&mut book, |b| b.confirm(s.site, at, &wrong));
    }
    book.confirm(s.site, at, &p).unwrap();
    let mut book = reopen(book, &work);
    rejected(&mut book, |b| b.confirm(s.site, at, &p));
    assert_eq!(book.attempts().len(), 1);
    assert_eq!(book.attempts()[0].confirmed(), Some(at));
}

#[test]
fn retry_keeps_the_sample_and_logical_input_but_may_change_preparation() {
    let work = accepted();
    let mut book = Book::new(&work).unwrap();
    let s = sample(1, 11);
    let mut log = archive(&s);
    let before = log.checkpoint();
    let retry = input("alpha", 2, PROMPT, "new-preparation");
    rejected(&mut book, |b| b.intent(&s, before, &retry));
    let at = record(&mut book, &mut log, &s, &first("alpha"));
    let mut book = reopen(book, &work);
    for wrong in [
        first("alpha"),
        input("alpha", 3, PROMPT, BODY),
        input("beta", 2, PROMPT, BODY),
        input("alpha", 2, "changed", BODY),
    ] {
        rejected(&mut book, |b| b.intent(&s, at, &wrong));
    }
    let mut changed_model = s.clone();
    changed_model.binding.model.push_str("-changed");
    for wrong in [
        Sample {
            begin: 2,
            ..s.clone()
        },
        Sample {
            round: 2,
            ..s.clone()
        },
        Sample {
            product_revision: "v2".into(),
            ..s.clone()
        },
        Sample {
            reply: sample(1, 12).reply,
            ..s.clone()
        },
        Sample {
            site: sample(1, 12).site,
            ..s.clone()
        },
        changed_model,
    ] {
        rejected(&mut book, |b| b.intent(&wrong, at, &retry));
    }
    let second = record(&mut book, &mut log, &s, &retry);
    let third = record(
        &mut book,
        &mut log,
        &s,
        &input("alpha", 3, PROMPT, "new-preparation"),
    );
    let book = reopen(book, &work);
    let mut attempts = book.by_site(s.source, s.site);
    for (number, previous, confirmed) in [(1, before, at), (2, at, second), (3, second, third)] {
        let row = attempts.next().unwrap();
        assert!(row.sample() == &s);
        assert_eq!(row.call_id(), "alpha");
        assert_eq!(row.number(), number);
        assert_eq!(row.before(), previous);
        assert_eq!(row.confirmed(), Some(confirmed));
    }
    assert!(attempts.next().is_none());
}

#[test]
fn each_origin_owns_one_contiguous_history_and_retries_cannot_cross_calls() {
    let work = accepted();
    let mut book = Book::new(&work).unwrap();
    let a = sample(1, 11);
    let b = sample(2, 12);
    let c = sample(1, 13);
    let mut left = archive(&a);
    let mut right = archive(&b);
    let start = left.checkpoint();
    let other = right.checkpoint();
    rejected(&mut book, |book| book.intent(&a, other, &first("alpha")));
    let at = record(&mut book, &mut left, &a, &first("alpha"));
    let mut book = reopen(book, &work);
    let beta = first("beta");
    rejected(&mut book, |book| book.intent(&b, at, &beta));
    rejected(&mut book, |book| book.intent(&c, start, &beta));
    rejected(&mut book, |book| {
        book.intent(
            &c,
            Checkpoint {
                seal: other.seal,
                ..at
            },
            &beta,
        )
    });
    let moved = Sample {
        source: b.source,
        ..c.clone()
    };
    rejected(&mut book, |book| book.intent(&moved, other, &beta));
    let borrowed = Sample {
        source: a.source,
        ..b.clone()
    };
    rejected(&mut book, |book| book.intent(&borrowed, at, &beta));
    let duplicate_site = Sample {
        site: a.site,
        ..b.clone()
    };
    rejected(&mut book, |book| book.intent(&duplicate_site, other, &beta));
    rejected(&mut book, |book| book.intent(&b, other, &first("alpha")));
    record(&mut book, &mut right, &b, &beta);
    rejected(&mut book, |book| {
        book.intent(&a, at, &input("alpha", 2, PROMPT, BODY))
    });
    record(&mut book, &mut left, &c, &first("gamma"));

    let book = reopen(book, &work);
    let calls: Vec<_> = book.attempts().iter().map(|row| row.call_id()).collect();
    assert_eq!(calls, ["alpha", "beta", "gamma"]);
    for (s, call) in [(&a, "alpha"), (&b, "beta"), (&c, "gamma")] {
        let mut rows = book.by_site(s.source, s.site);
        let row = rows.next().unwrap();
        assert_eq!(row.call_id(), call);
        assert!(row.sample() == s);
        assert!(rows.next().is_none());
    }
    assert!(book.by_site(b.source, a.site).next().is_none());
    assert!(book.by_site(a.source, b.site).next().is_none());
}

#[test]
fn only_admitted_origins_with_matching_scope_and_valid_sampling_bounds_can_start() {
    let mut book = Book::new(&accepted()).unwrap();
    let s = sample(1, 11);
    let mut log = archive(&s);
    let before = log.checkpoint();
    let p = first("alpha");
    let mut changed = s.clone();
    changed.origin.session.push_str("-changed");
    changed.binding.session.clone_from(&changed.origin.session);
    let mut wrong_store = s.clone();
    wrong_store.origin.store.push_str("-changed");
    let mut wrong_branch = s.clone();
    wrong_branch.origin.branch.push_str("-changed");
    let mut wrong_session = s.clone();
    wrong_session.binding.session.push_str("-other");
    let mut wrong_product = s.clone();
    wrong_product.binding.product.push_str("-other");
    let mut wrong_workspace = s.clone();
    wrong_workspace.binding.workspace.push_str("-other");
    for wrong in [
        changed,
        wrong_store,
        wrong_branch,
        wrong_session,
        wrong_product,
        wrong_workspace,
        Sample {
            source: [0; 32],
            ..s.clone()
        },
        Sample {
            begin: 0,
            ..s.clone()
        },
        Sample {
            begin: s.reply.head() + 1,
            ..s.clone()
        },
        Sample {
            round: 0,
            ..s.clone()
        },
    ] {
        rejected(&mut book, |b| b.intent(&wrong, before, &p));
    }
    for revision in [String::new(), "v\n2".into(), "版".repeat(86)] {
        let wrong = Sample {
            product_revision: revision,
            ..s.clone()
        };
        rejected(&mut book, |b| b.intent(&wrong, before, &p));
    }
    let boundary = Sample {
        begin: s.reply.head(),
        product_revision: "版".repeat(85) + "1",
        ..s
    };
    record(&mut book, &mut log, &boundary, &p);
    assert_eq!(book.attempts().len(), 1);
}

#[test]
fn restore_rejects_stale_damaged_or_incomplete_frames() {
    let work = accepted();
    let mut book = Book::new(&work).unwrap();
    let old = book.freeze().unwrap();
    let s = sample(1, 11);
    let mut log = archive(&s);
    let p = first("alpha");
    book.intent(&s, log.checkpoint(), &p).unwrap();
    let pending = book.freeze().unwrap();
    book.confirm(s.site, log.append(s.site.id(), &p).unwrap(), &p)
        .unwrap();
    let current = book.freeze().unwrap();
    assert_ne!(old.seal, pending.seal);
    assert_ne!(pending.seal, current.seal);
    assert!(Book::restore(&work, pending.seal, &current.bytes).is_err());
    let mut damaged = current.bytes.clone();
    damaged[0] ^= 1;
    let mut extended = current.bytes.clone();
    extended.push(0);
    let truncated = &current.bytes[..current.bytes.len() - 1];
    for wrong in [
        &old.bytes[..],
        &pending.bytes,
        &damaged,
        &extended,
        truncated,
        &[],
    ] {
        assert!(Book::restore(&work, current.seal, wrong).is_err());
    }
    let restored = Book::restore(&work, current.seal, &current.bytes).unwrap();
    assert_eq!(restored.attempts().len(), 1);
    assert_eq!(restored.attempts()[0].confirmed(), Some(log.checkpoint()));
}

#[test]
fn only_the_original_acceptance_on_the_original_ledger_can_open_the_book() {
    let foreign = accepted();
    let Event::Accepted(original) = foreign.history()[0].event() else {
        panic!("expected acceptance");
    };
    let mut ledger = Ledger::new(original.work.scope.clone()).unwrap();
    let head = ledger.accept(original.clone()).unwrap();
    let frame = ledger.capture(&head).unwrap();
    let work = Readback::open(&frame.mark, &frame.bytes).unwrap();
    assert_eq!(foreign.mark().work, work.mark().work);
    assert_ne!(foreign.mark().ledger, work.mark().ledger);
    let book = Book::new(&work).unwrap().freeze().unwrap();

    let mut next = original.clone();
    next.operation.push_str("-next");
    next.work.id.push_str("-next");
    next.batch.push_str("-next");
    let another = ledger.accept(next).unwrap();
    let second = ledger.capture(&another).unwrap();
    let other = Readback::open(&second.mark, &second.bytes).unwrap();
    assert_eq!(other.mark().ledger, work.mark().ledger);
    assert_ne!(other.mark().work, work.mark().work);

    let link = Link {
        operation: "note-after-acceptance".into(),
        step: original.steps[0].id.clone(),
        source: Source {
            work: original.work.clone(),
            origin: original.origins[0].clone(),
            position: 1,
            version: "v1".into(),
        },
    };
    let updated = ledger.link(&head, link).unwrap();
    let newer = ledger.capture(&updated).unwrap();
    let later = Readback::open(&newer.mark, &newer.bytes).unwrap();
    assert!(Book::new(&later).is_err());
    for wrong in [&foreign, &other, &later] {
        assert!(Book::restore(wrong, book.seal, &book.bytes).is_err());
    }
    let original_again = Readback::open(&frame.mark, &frame.bytes).unwrap();
    let reopened = Book::restore(&original_again, book.seal, &book.bytes).unwrap();
    assert_eq!(reopened.accepted(), work.mark());
    assert!(reopened.attempts().is_empty());
}

// 只在正式编码测试中触碰 v1 字节，冒充上游写坏但摘要确实匹配的帧。
fn reject_signed(work: &Readback, bytes: &[u8], error: Error) {
    use sha2::{Digest, Sha256};
    let seal = Sha256::digest(bytes).into();
    assert_eq!(Book::restore(work, seal, bytes).err(), Some(error));
}

#[test]
fn matching_seal_cannot_legalize_a_bad_header_or_row() {
    let work = accepted();
    let mut book = Book::new(&work).unwrap();
    let s = sample(1, 1);
    record(&mut book, &mut archive(&s), &s, &first("start"));
    let text = String::from_utf8(book.freeze().unwrap().bytes).unwrap();
    let (header, row) = text.split_once('\n').unwrap();
    for (old, new, error) in [
        ("\"version\":1", "\"version\":2", Error::Evidence),
        ("\"version\":1", "\"version\": 1", Error::Invalid),
        ("\"call\":\"start\"", "\"call\":\"a b\"", Error::Invalid),
        ("\"number\":1", "\"number\":0", Error::Invalid),
        ("\"number\":1", "\"number\":4", Error::Invalid),
        ("\"number\":1", "\"number\":2", Error::Conflict),
        ("\"count\":0", "\"count\":4294967295", Error::Conflict),
        ("\"count\":1", "\"count\":2", Error::Conflict),
        ("\"round\":1", "\"round\":0", Error::Invalid),
    ] {
        let bad = text.replacen(old, new, 1);
        assert_ne!(bad, text);
        reject_signed(&work, bad.as_bytes(), error);
    }
    reject_signed(&work, format!("{text}\n{row}").as_bytes(), Error::Conflict);
    reject_signed(&work, format!("{header}\n").as_bytes(), Error::Invalid);
    reject_signed(&work, &vec![b' '; 8001], Error::Capacity);
    assert_eq!(
        Book::restore(&work, [0; 32], &vec![0; (32 << 20) + 1]).err(),
        Some(Error::Capacity)
    );
}
