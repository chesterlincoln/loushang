use super::Error as E;
use super::*;
use crate::harnesswork::{attempts::*, lifecycle::*, *};
use std::{fs, os::unix::fs::PermissionsExt};
struct Local;
impl Reader for Local {
    fn read(&self, _: &Source) -> Result<Proof, Issue> {
        Err(Issue::Missing)
    }
    fn current(&self, _: &WorkId) -> Result<Artifact, Issue> {
        Err(Issue::Missing)
    }
}
impl Supervisor for Local {
    fn certify(&self, h: &Receipt, c: &Command) -> Result<Certificate, Issue> {
        Ok(Certificate {
            head: h.clone(),
            command: c.clone(),
            id: "fixture".into(),
            decision: if c.action == Action::Close {
                Decision::CancelSettled
            } else {
                Decision::Ready
            },
        })
    }
}
fn private() -> (tempfile::TempDir, File) {
    let d = tempfile::tempdir().unwrap();
    fs::set_permissions(d.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let f = File::open(d.path()).unwrap();
    (d, f)
}
fn exercise(mode: u8) {
    let (_a, data) = private();
    let (_b, index) = private();
    let work = WorkId {
        scope: Scope {
            product: "books".into(),
            workspace: "city".into(),
        },
        id: "w".into(),
    };
    let mut b = Ledger::new(work.scope.clone()).unwrap();
    let key = Key {
        ledger: b.archive_id(),
        work: work.clone(),
    };
    let mut j = Journal::reserve(&mut b, &key, &data, &index).unwrap();
    let a = Admission {
        operation: "a".into(),
        work,
        target: "t".into(),
        revision: 1,
        batch: "b".into(),
        method: "m".into(),
        method_revision: 1,
        binding: "s".into(),
        steps: ["one", "two"]
            .map(|s| Step {
                id: s.into(),
                role: s.into(),
            })
            .to_vec(),
        origins: vec![Origin {
            store: "origin".into(),
            session: "s".into(),
            branch: "b".into(),
        }],
    };
    let mut h = b.accept(a).unwrap();
    let intermediate = b.capture(&h).unwrap().mark;
    let src = Evidence::new(Local);
    let mut prior = None;
    for (op, action) in [
        ("start", Action::Start),
        ("cancel", Action::Cancel),
        ("close", Action::Close),
    ] {
        let cmd = Command {
            operation: op.into(),
            actor: "owner".into(),
            action,
        };
        let Change::Applied(next) = b.control(&h, cmd, &src).unwrap() else {
            panic!()
        };
        h = next;
        if op != "close" {
            let Ack::Stored(m) = j.append(&b, &h).unwrap() else {
                panic!()
            };
            prior = Some(m);
        }
    }
    assert_eq!(h.sequence(), 6);
    FAIL.set(mode);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| j.append(&b, &h)));
    if mode > 10 {
        assert!(result.is_err())
    } else {
        assert_eq!(result.unwrap(), Err(E::Unconfirmed))
    }
    assert_eq!(j.status(), Status::Uncertain(prior.clone()));
    assert_eq!(j.append(&b, &h), Err(E::Fenced));
    assert_eq!(load(&key, None, &data, &index).err(), Some(E::Busy));
    drop(j);
    let cold = load(&key, prior.as_ref(), &data, &index);
    match mode {
        1 => {
            let past = cold.unwrap();
            assert_eq!(past.mark().sequence, 2);
            assert!(past.find("close").is_none());
        }
        2 => assert_eq!(cold.err(), Some(E::Incomplete)),
        3 | 13 => {
            let past = cold.unwrap();
            assert_eq!(past.mark().sequence, 6);
            assert_eq!(
                load(&key, Some(&intermediate), &data, &index).err(),
                Some(E::Conflict)
            );
            assert_eq!(past.find("close").unwrap().sequence(), 6);
            assert_eq!(
                past.view().unwrap().lifecycle().phase,
                Phase::Terminal(Outcome::Cancelled)
            );
        }
        _ => panic!(),
    }
}
#[test]
fn before_real_append() {
    exercise(1)
}
#[test]
fn after_data_sync() {
    exercise(2)
}
#[test]
fn before_ack_return() {
    exercise(3)
}
#[test]
fn unwinding_after_confirmation_is_fenced() {
    exercise(13)
}

#[test]
fn creating_only_control_consumes_the_identity() {
    let (_a, data) = private();
    let (_b, index) = private();
    let work = WorkId {
        scope: Scope {
            product: "office".into(),
            workspace: "site".into(),
        },
        id: "new".into(),
    };
    let mut book = Ledger::new(work.scope.clone()).unwrap();
    let key = Key {
        ledger: book.archive_id(),
        work,
    };
    FAIL.set(4);
    assert_eq!(
        Journal::reserve(&mut book, &key, &data, &index).err(),
        Some(E::Unconfirmed)
    );
    assert_eq!(load(&key, None, &data, &index).err(), Some(E::Incomplete));
    let (_c, new_data) = private();
    let (_d, new_index) = private();
    assert_eq!(
        Journal::reserve(&mut book, &key, &new_data, &new_index).err(),
        Some(E::Occupied)
    );
    assert_eq!(
        load(&key, None, &new_data, &new_index).err(),
        Some(E::Missing)
    );
}
