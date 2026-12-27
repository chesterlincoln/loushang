//! Start only with the original preparation journal and sampling identity.
//! Equal scope, names, calls and text are intentional.
#[path = "work_support/mod.rs"]
mod support;
use loushang::{
    harness::model_input::archive::Archive,
    production::handoff::{Book, owner},
};
use support::{accepted, input, sample};
fn pending(source: u8, site: u8) -> Book {
    let mut s = sample(1, site);
    s.source = [source; 32];
    let mut book = Book::new(&accepted()).unwrap();
    let log = Archive::new(s.source).unwrap();
    book.intent(&s, log.checkpoint(), &input("review", 1, "same", "same"))
        .unwrap();
    book
}

#[test]
fn reverse_lookup_requires_the_original_source_and_one_owner() {
    let a = pending(1, 1);
    let b = pending(2, 1);
    let s = sample(1, 1);
    assert_eq!(a.accepted().work, b.accepted().work);
    assert_ne!(a.accepted().ledger, b.accepted().ledger);
    let found = owner(&[&b, &a], s.source, s.site).unwrap();
    assert_eq!(found.accepted(), a.accepted());
    assert_eq!(found.by_site(s.source, s.site).count(), 1);
    assert!(owner(&[&b], s.source, s.site).is_err());
    assert!(owner(&[&a], s.source, sample(1, 2).site).is_err());
    let conflict = pending(1, 2);
    assert!(owner(&[&a, &conflict], s.source, s.site).is_err());
}

#[test]
fn stale_and_newer_books_for_one_work_are_not_independent() {
    let work = accepted();
    let stale = Book::new(&work).unwrap();
    let mut next = Book::new(&work).unwrap();
    let s = sample(1, 1);
    let before = Archive::new(s.source).unwrap().checkpoint();
    next.intent(&s, before, &input("title", 1, "draft", "1"))
        .unwrap();
    assert!(owner(&[&stale, &next], s.source, s.site).is_err());
}
