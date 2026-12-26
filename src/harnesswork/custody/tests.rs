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

struct Verified(Admission, Mark);
impl rebuild::ArchiveReader for Verified {
    fn admission(&self, _: &WorkId) -> Result<rebuild::Original<Admission>, Issue> {
        Ok(rebuild::Original {
            ledger: self.1.ledger,
            work: self.1.work.clone(),
            value: self.0.clone(),
        })
    }
    fn read(&self, _: &Source) -> Result<rebuild::Original<rebuild::Observation>, Issue> {
        Err(Issue::Missing)
    }
    fn current(&self, _: &WorkId) -> Result<rebuild::Original<Artifact>, Issue> {
        Err(Issue::Missing)
    }
}
impl resume::Authority for Verified {
    fn anchor(&self, _: &Key) -> Result<Mark, Issue> {
        Ok(self.1.clone())
    }
    fn authorize(&self, _: &Mark, _: &[Entry], _: Option<&resume::Update>) -> Result<(), Issue> {
        Ok(())
    }
    fn settled(&self, _: &Key, _: u64) -> Result<rebuild::Original<resume::Settlement>, Issue> {
        Err(Issue::Missing)
    }
    fn certify(&self, _: &Receipt, _: &Command) -> Result<Certificate, Issue> {
        Err(Issue::Missing)
    }
}

fn interrupt_resume(stage: u8) {
    use resume::{Error as R, Update, Writer};
    let (_a, data) = private();
    let (_b, index) = private();
    let work = WorkId {
        scope: Scope {
            product: "stock".into(),
            workspace: "site".into(),
        },
        id: "one".into(),
    };
    let mut b = Ledger::new(work.scope.clone()).unwrap();
    let key = Key {
        ledger: b.archive_id(),
        work: work.clone(),
    };
    let mut j = Journal::reserve(&mut b, &key, &data, &index).unwrap();
    let admission = Admission {
        operation: "new".into(),
        work,
        target: "audit".into(),
        revision: 1,
        batch: "b".into(),
        method: "audit".into(),
        method_revision: 1,
        binding: "snap".into(),
        steps: ["make", "review"]
            .map(|id| Step {
                id: id.into(),
                role: id.into(),
            })
            .to_vec(),
        origins: vec![Origin {
            store: "origin".into(),
            session: "s".into(),
            branch: "main".into(),
        }],
    };
    let cmd = |id: &str, action| Command {
        operation: id.into(),
        actor: "owner".into(),
        action,
    };
    let h = b.accept(admission.clone()).unwrap();
    let Change::Applied(start) = b
        .control(&h, cmd("start", Action::Start), &Evidence::new(Local))
        .unwrap()
    else {
        panic!()
    };
    let Ack::Stored(anchor) = j.append(&b, &start).unwrap() else {
        panic!()
    };
    drop(j);
    drop(b);
    let open = || {
        Writer::open(
            &key,
            &anchor,
            &anchor,
            &data,
            &index,
            Verified(admission.clone(), anchor.clone()),
        )
    };
    if stage >= 5 {
        FAIL.set(stage);
        assert_eq!(open().err(), Some(R::Store(E::Unconfirmed)));
        assert_eq!(
            load(&key, Some(&anchor), &data, &index).unwrap().mark(),
            &anchor
        );
        return;
    }
    let mut w = open().unwrap();
    FAIL.set(stage);
    let pause = Update::Control(cmd("pause", Action::Pause));
    assert_eq!(
        w.append(&anchor, pause.clone()),
        Err(R::Store(E::Unconfirmed))
    );
    assert_eq!(w.append(&anchor, pause), Err(R::Store(E::Fenced)));
    assert_eq!(w.mark(), &anchor);
    assert_eq!(w.history().len(), 2);
    assert_eq!(w.find("pause"), None);
    drop(w);
    let cold = load(&key, Some(&anchor), &data, &index);
    match stage {
        1 => assert_eq!(cold.unwrap().mark(), &anchor),
        2 => assert_eq!(cold.err(), Some(E::Incomplete)),
        3 => {
            let visible = cold.unwrap();
            assert_eq!(visible.find("pause").unwrap().sequence(), 2);
            assert_eq!(open().err(), Some(R::Store(E::Stale)));
            // 夹具已独立证实丢失的是回执，旧调用静止，原处置和介质均无异常。
            let mut next = Writer::open(
                &key,
                &anchor,
                visible.mark(),
                &data,
                &index,
                Verified(admission.clone(), anchor.clone()),
            )
            .unwrap();
            assert_eq!(
                next.append(visible.mark(), Update::Control(cmd("pause", Action::Pause))),
                Err(R::Work(crate::harnesswork::Error::Conflict))
            );
            let confirmed = next
                .append(
                    visible.mark(),
                    Update::Control(cmd("cancel", Action::Cancel)),
                )
                .unwrap();
            drop(next);
            let final_read = load(&key, Some(&confirmed), &data, &index).unwrap();
            assert_eq!(final_read.find("cancel").unwrap().sequence(), 3);
            assert_eq!(final_read.find("pause").unwrap().sequence(), 2);
        }
        _ => unreachable!(),
    }
}

#[test]
fn reopening_requires_both_file_and_both_directory_syncs() {
    for stage in 5..=8 {
        interrupt_resume(stage)
    }
}
#[test]
fn resumed_writer_hides_unconfirmed_tail_at_every_append_failure() {
    for stage in 1..=3 {
        interrupt_resume(stage)
    }
}
