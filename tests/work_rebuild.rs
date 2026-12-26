mod rebuild_support;
use loushang::harnesswork::{attempts::*, lifecycle::*, rebuild::*, *};
use rebuild_support::*;
use sha2::{Digest, Sha256};
fn open(f: &Frame) -> Readback {
    Readback::open(&f.mark, &f.bytes).unwrap()
}
fn reject(f: &Frame, e: Fault) {
    assert_eq!(Readback::open(&f.mark, &f.bytes).err(), Some(e))
}
fn rehash(f: &mut Frame) {
    f.mark.digest = Sha256::digest(&f.bytes).into()
}

#[test]
fn admission_intent_dispatch_pause_and_unknown_are_distinct() {
    let mut r = Rig::new();
    let first = r.capture();
    assert_eq!(first, r.capture());
    assert_eq!(first.mark.sequence, 0);
    let b = open(&first);
    assert_eq!(b.view().unwrap().admission(), &admission());
    assert_eq!(b.view().unwrap().lifecycle().phase, Phase::Unmanaged);
    assert_eq!(
        b.audit(&r.store),
        Ok(Support {
            reports: 0,
            material: None
        })
    );
    let original = r.head.clone();
    let start = r.control(Action::Start);
    let intent = r.attempt(None);
    let before = r.capture();
    let b = open(&before);
    let v = b.view().unwrap();
    assert_eq!(v.lifecycle().dispatched, None);
    assert_eq!(
        v.progress(),
        &Progress::Pending(b.find("a-1").unwrap().clone())
    );
    assert!(b.find("unconfirmed").is_none());
    r.control(Action::Dispatch(intent.clone()));
    r.control(Action::Pause);
    let paused = r.capture();
    r.control(Action::Resume);
    let current = r.capture();
    assert_eq!(current.mark.ledger, first.mark.ledger);
    assert_eq!(r.book.capture(&original), Err(Fault::Stale));
    assert_eq!(r.book.capture(&start), Err(Fault::Stale));
    drop(r);
    let p = open(&paused);
    assert_eq!(p.view().unwrap().lifecycle().phase, Phase::Paused);
    let b = open(&current);
    let v = b.view().unwrap();
    assert_eq!(v.lifecycle().phase, Phase::Running);
    assert_eq!(v.lifecycle().dispatched.as_ref(), b.find("a-1"));
    assert_ne!(b.find("a-1"), Some(&intent));
    assert_eq!(open(&first).history().len(), 1);
    assert_eq!(
        View::replay(b.find("enroll").unwrap(), &b.history()[..1])
            .unwrap()
            .lifecycle()
            .phase,
        Phase::Unmanaged
    );
}
#[test]
fn isolated_receipts_and_archive_identity_even_with_equal_contents() {
    let a = Rig::new();
    let mut b = Rig::new();
    let f = a.capture();
    let other = b.capture();
    assert_ne!(f.mark.ledger, other.mark.ledger);
    assert_eq!(a.book.capture(&b.head), Err(Fault::Foreign));
    let one = open(&f);
    let two = open(&f);
    assert_ne!(one.find("enroll"), two.find("enroll"));
    for h in [one.find("enroll").unwrap(), two.find("enroll").unwrap()] {
        assert_eq!(a.book.capture(h), Err(Fault::Foreign));
        assert_eq!(b.book.capture(h), Err(Fault::Foreign));
        let source = Source {
            work: admission().work,
            origin: admission().origins[0].clone(),
            position: 1,
            version: "v1".into(),
        };
        assert_eq!(
            b.book.link(
                h,
                Link {
                    operation: "foreign".into(),
                    step: "produce".into(),
                    source
                }
            ),
            Err(Error::Foreign)
        );
    }
    assert_eq!(one.audit(&b.store), Err(Fault::Foreign));
    let mut mixed = f.clone();
    mixed.mark.ledger = other.mark.ledger;
    reject(&mixed, Fault::Foreign);
    let mut second = admission();
    second.operation = "next".into();
    second.work.id = "new".into();
    second.batch = "two".into();
    let h = b.book.accept(second).unwrap();
    let mut f = b.book.capture(&h).unwrap();
    f.mark.work = other.mark.work;
    reject(&f, Fault::Foreign);
}
#[test]
fn completion_does_not_imply_freshness_or_authority() {
    let r = completed();
    let f = r.capture();
    let mut original = r.store;
    drop(r.book);
    let b = open(&f);
    assert_eq!(b.mark(), &f.mark);
    assert_eq!(original.reads.get(), 0);
    assert_eq!(
        b.view().unwrap().lifecycle().phase,
        Phase::Terminal(Outcome::Completed)
    );
    assert_eq!(b.find("c-21"), Some(b.view().unwrap().head()));
    assert_eq!(b.history().len(), 26);
    assert!(matches!(
        b.history()[5].event(),
        Event::Reported(_, Finding::Failed(Failure::Execution))
    ));
    assert!(matches!(
        b.history()[13].event(),
        Event::Reported(
            _,
            Finding::Checked {
                verdict: Verdict::Rejected,
                ..
            }
        )
    ));
    for i in 1..=2 {
        assert_eq!(
            b.audit(&original),
            Ok(Support {
                reports: 5,
                material: Some(inventory("r2"))
            })
        );
        assert_eq!(original.reads.get(), i * 5);
    }
    for issue in [
        Issue::Missing,
        Issue::Busy,
        Issue::Denied,
        Issue::Corrupt,
        Issue::Unconfirmed,
        Issue::TimedOut,
        Issue::Unsupported,
    ] {
        original.issue = Some(issue);
        assert_eq!(b.audit(&original), Err(Fault::Evidence(issue)));
    }
    original.issue = None;
    original.artifact = Some(inventory("changed"));
    assert_eq!(b.audit(&original), Err(Fault::Outdated));
    original.items[0].effect = "wrong".into();
    assert_eq!(b.audit(&original), Err(Fault::Mismatch));
    assert_eq!(
        b.view().unwrap().lifecycle().phase,
        Phase::Terminal(Outcome::Completed)
    );
}
#[test]
fn all_proof_fields_and_original_binding_are_checked() {
    let mut r = completed();
    let b = open(&r.capture());
    let original = r.store.items[4].clone();
    for n in 0..9 {
        let mut x = original.clone();
        match n {
            0 => x.source.version = "old".into(),
            1 => x.source.origin.branch = "other".into(),
            2 => x.source.work.id = "other".into(),
            3 => x.attempt += 1,
            4 => x.actor = "worker".into(),
            5 => x.effect = "changed".into(),
            6 => x.subject = Some(1),
            7 => {
                x.result = ObservationResult::Checked {
                    artifact: inventory("r1"),
                    verdict: Verdict::Passed,
                }
            }
            _ => {
                x.result = ObservationResult::Checked {
                    artifact: inventory("r2"),
                    verdict: Verdict::Rejected,
                }
            }
        }
        r.store.items[4] = x;
        assert_eq!(b.audit(&r.store), Err(Fault::Mismatch));
    }
    r.store.items[4] = original;
    r.store.bind.method_revision += 1;
    assert_eq!(b.audit(&r.store), Err(Fault::Mismatch));
    r.store.work.id = "elsewhere".into();
    assert_eq!(b.audit(&r.store), Err(Fault::Foreign));
}
#[test]
fn pending_review_still_checks_the_produced_version() {
    let mut r = Rig::new();
    r.control(Action::Start);
    let a = r.finish(None, Finding::Produced(inventory("r1")));
    r.attempt(Some(a));
    let b = open(&r.capture());
    assert_eq!(b.audit(&r.store).unwrap().material, Some(inventory("r1")));
    r.store.artifact = None;
    assert_eq!(b.audit(&r.store), Err(Fault::Evidence(Issue::Missing)));
    r.store.artifact = Some(inventory("r2"));
    assert_eq!(b.audit(&r.store), Err(Fault::Outdated));
}
#[test]
fn failed_work_can_have_matching_evidence() {
    let mut r = Rig::new();
    r.control(Action::Start);
    r.finish(None, Finding::Failed(Failure::Input));
    r.close(Decision::Settled);
    let b = open(&r.capture());
    assert_eq!(
        b.view().unwrap().lifecycle().phase,
        Phase::Terminal(Outcome::Failed)
    );
    assert_eq!(
        b.audit(&r.store),
        Ok(Support {
            reports: 1,
            material: None
        })
    );
}
#[test]
fn cancellation_is_not_the_same_as_failed_cleanup() {
    for (dispatched, d, outcome) in [
        (true, Decision::CancelFailed, Outcome::Failed),
        (false, Decision::CancelSettled, Outcome::Cancelled),
    ] {
        let mut r = Rig::new();
        r.control(Action::Start);
        let a = r.attempt(None);
        if dispatched {
            r.control(Action::Dispatch(a.clone()));
        }
        let cancel = r.control(Action::Cancel);
        let b = open(&r.capture());
        assert!(matches!(
            b.view().unwrap().lifecycle().phase,
            Phase::Cancelling(_)
        ));
        assert_eq!(
            b.view().unwrap().lifecycle().dispatched.is_some(),
            dispatched
        );
        r.report(&a, Finding::Stopped { cancel, dispatched });
        r.close(d);
        let b = open(&r.capture());
        assert_eq!(
            b.view().unwrap().lifecycle().phase,
            Phase::Terminal(outcome)
        );
        assert_eq!(b.audit(&r.store).unwrap().reports, 1);
        r.store.items[0].result = ObservationResult::Stopped {
            cancel: 0,
            dispatched,
        };
        assert_eq!(b.audit(&r.store), Err(Fault::Mismatch));
    }
}

#[test]
fn invalid_anchor_truncation_append_and_size_are_rejected() {
    let original = completed().capture();
    let mut f = original.clone();
    f.mark.sequence -= 1;
    reject(&f, Fault::Stale);
    f.mark.sequence = u64::MAX;
    reject(&f, Fault::Capacity);
    for n in [0, 1, original.bytes.len() / 2, original.bytes.len() - 1] {
        let mut f = original.clone();
        f.bytes.truncate(n);
        reject(&f, Fault::Corrupt);
    }
    let mut f = original.clone();
    f.bytes.extend_from_slice(&original.bytes);
    reject(&f, Fault::Corrupt);
    f.bytes.resize(32 * 1024 * 1024 + 1, 0);
    reject(&f, Fault::Capacity);
    let mut f = original;
    f.bytes.pop();
    rehash(&mut f);
    reject(&f, Fault::Corrupt);
}

#[test]
fn old_complete_prefix_is_historical_only() {
    let mut r = Rig::new();
    r.control(Action::Start);
    let pre = r.capture();
    r.finish(None, Finding::Failed(Failure::Input));
    r.close(Decision::Settled);
    let post = r.capture();
    assert_eq!(
        Readback::open(&post.mark, &pre.bytes).err(),
        Some(Fault::Corrupt)
    );
    let old = open(&pre);
    assert_eq!(old.view().unwrap().lifecycle().phase, Phase::Running);
    assert!(old.find("r-2").is_none());
    assert_eq!(
        open(&post).view().unwrap().lifecycle().phase,
        Phase::Terminal(Outcome::Failed)
    );
}

#[test]
fn uncontrolled_attempt_does_not_become_controlled() {
    let mut r = Rig::new();
    let a = r.attempt(None);
    r.report(&a, Finding::Produced(inventory("r1")));
    let b = open(&r.capture());
    assert_eq!(b.view().unwrap().lifecycle().phase, Phase::Unmanaged);
    assert_eq!(b.audit(&r.store).unwrap().material, Some(inventory("r1")));
}

#[test]
fn longest_inputs_and_full_interleaved_links() {
    let id = "s".repeat(128);
    let mut a = admission();
    a.work.id = id.clone();
    a.work.scope.product = id.clone();
    a.work.scope.workspace = id.clone();
    a.origins = (0..128)
        .map(|i| Origin {
            store: id.clone(),
            session: format!("{i:0128}"),
            branch: id.clone(),
        })
        .collect();
    a.steps = (0..128)
        .map(|i| Step {
            id: format!("{i:0128}"),
            role: id.clone(),
        })
        .collect();
    let mut ledger = Ledger::new(a.work.scope.clone()).unwrap();
    let mut head = ledger.accept(a.clone()).unwrap();
    for n in 1..=16_384 {
        let source = Source {
            work: a.work.clone(),
            origin: a.origins[n % 128].clone(),
            position: n as u64,
            version: id.clone(),
        };
        head = ledger
            .link(
                &head,
                Link {
                    operation: format!("{n:0128}"),
                    step: a.steps[n % 128].id.clone(),
                    source,
                },
            )
            .unwrap();
    }
    let f = ledger.capture(&head).unwrap();
    let b = open(&f);
    assert_eq!(b.history().len(), 16_385);
    assert_eq!(b.view().unwrap().admission(), &a);
    assert_eq!(b.view().unwrap().progress(), &Progress::Idle);
    assert_eq!(
        b.find(&format!("{:0128}", 16_384)).unwrap().sequence(),
        16_384
    );
    println!("links=16384 long_fields=128 bytes={}", f.bytes.len());
}

// 原型 v1 专用故障注入。公开行为测试不依赖此行布局。
#[test]
fn malformed_but_rehashed_rows_do_not_become_history() {
    let f = completed().capture();
    let lines = String::from_utf8(f.bytes.clone())
        .unwrap()
        .lines()
        .map(String::from)
        .collect::<Vec<_>>();
    let fault = |rows: Vec<String>, e: Fault| {
        let mut x = f.clone();
        x.bytes = (rows.join("\n") + "\n").into_bytes();
        x.mark.sequence = rows.len() as u64 - 3;
        rehash(&mut x);
        reject(&x, e);
    };
    let mut rows = lines.clone();
    rows[0] = "HW2".into();
    fault(rows, Fault::Unsupported);
    let mut rows = lines.clone();
    rows[3].push(' ');
    fault(rows, Fault::Corrupt);
    let mut rows = lines.clone();
    rows.swap(4, 5);
    fault(rows, Fault::InvalidHistory);
    let mut rows = lines.clone();
    rows.remove(4);
    fault(rows, Fault::InvalidHistory);
    for missing in 1..=3 {
        fault(
            lines[..lines.len() - missing].to_vec(),
            Fault::InvalidHistory,
        )
    }
    for (n, from, to) in [
        (2, "worker", "reviewer"),
        (3, "Dispatch\":2", "Dispatch\":18446744073709551615"),
        (5, "r-2\",2,4", "r-2\",0,4"),
        (5, "r-2", "a-1"),
        (22, "produce", "review"),
        (24, "Completed", "Failed"),
        (25, "Settled", "Cancelled"),
        (25, "Completed", "Failed"),
    ] {
        let mut rows = lines.clone();
        let i = 2 + n;
        rows[i] = rows[i].replace(from, to);
        assert_ne!(rows[i], lines[i], "{n}");
        fault(rows, Fault::InvalidHistory)
    }
}

#[test]
fn original_identity_is_checked_at_each_read() {
    struct Rebound<'a>(&'a Store, bool);
    impl ArchiveReader for Rebound<'_> {
        fn admission(&self, w: &WorkId) -> Result<Original<Admission>, Issue> {
            self.0.admission(w)
        }
        fn read(&self, s: &Source) -> Result<Original<Observation>, Issue> {
            let mut answer = self.0.read(s)?;
            if self.1 && s.position == 5 {
                answer.ledger[0] ^= 1
            }
            Ok(answer)
        }
        fn current(&self, w: &WorkId) -> Result<Original<Artifact>, Issue> {
            let mut answer = self.0.current(w)?;
            answer.work.scope.product = "other".into();
            Ok(answer)
        }
    }
    let r = completed();
    let b = open(&r.capture());
    for mismatch in [true, false] {
        assert_eq!(b.audit(&Rebound(&r.store, mismatch)), Err(Fault::Foreign));
    }
    assert_eq!(r.store.reads.get(), 10);
}

#[path = "../examples/work_rebuild_support/mod.rs"]
mod old;
#[test]
fn prototype_frame_is_readable_but_cannot_be_extended() {
    let mark = old::trusted_mark();
    let b = Readback::open(&mark, old::HISTORY).unwrap();
    assert_eq!(b.history().len(), 26);
    assert_eq!(b.find("c-21").unwrap().sequence(), 25);
    for i in 22..=24 {
        let view = View::replay(b.history()[i].receipt(), &b.history()[..=i]).unwrap();
        assert_eq!(view.lifecycle().phase, Phase::Closing);
    }
    assert_eq!(
        b.audit(&old::Sample(inventory("r2"))),
        Ok(Support {
            reports: 5,
            material: Some(inventory("r2"))
        })
    );
    assert_eq!(b.audit(&old::Sample(inventory("r3"))), Err(Fault::Outdated));
    assert_eq!(
        b.view().unwrap().lifecycle().phase,
        Phase::Terminal(Outcome::Completed)
    );
    let mut frame = Frame {
        mark,
        bytes: old::HISTORY.to_vec(),
    };
    frame.mark.sequence += 1;
    frame.bytes.extend_from_slice(
        b"[26,{\"Link\":[\"next\",\"produce\",\"primary\",\"one\",\"main\",6,\"v-26\"]}]\n",
    );
    rehash(&mut frame);
    reject(&frame, Fault::InvalidHistory);
}

#[test]
fn exact_work_limit_and_one_extra() {
    let mut r = Rig::new();
    r.control(Action::Start);
    for _ in 0..128 {
        r.finish(None, Finding::Failed(Failure::Execution));
    }
    for n in 129..=16_384 {
        let link = Link {
            operation: format!("note-{n}"),
            step: "produce".into(),
            source: Source {
                work: r.store.work.clone(),
                origin: r.store.bind.origins[0].clone(),
                position: n,
                version: "v".into(),
            },
        };
        r.head = r.book.link(&r.head, link).unwrap();
    }
    for _ in 0..64 {
        r.control(Action::Pause);
        r.control(Action::Resume);
    }
    r.control(Action::Cancel);
    r.close(Decision::CancelSettled);
    let mut frame = r.capture();
    let b = open(&frame);
    assert_eq!(frame.mark.sequence, 16_902);
    assert_eq!(b.history().len(), 16_903);
    assert_eq!(
        b.view().unwrap().lifecycle().phase,
        Phase::Terminal(Outcome::Cancelled)
    );
    assert_eq!(b.audit(&r.store).unwrap().reports, 128);
    frame
        .bytes
        .extend_from_slice(b"[16903,{\"Plan\":\"Cancelled\"}]\n");
    rehash(&mut frame);
    reject(&frame, Fault::Capacity);
    frame.mark.sequence += 1;
    reject(&frame, Fault::Capacity);
}

#[test]
fn precedence_and_noncanonical_header() {
    let mut f = Rig::new().capture();
    let saved = f.mark.clone();
    f.mark.ledger[0] ^= 1;
    let i = f.bytes.len() - 2;
    f.bytes[i] = b'?';
    reject(&f, Fault::Corrupt);
    rehash(&mut f);
    reject(&f, Fault::Foreign);
    f.mark.ledger = saved.ledger;
    reject(&f, Fault::Corrupt);
    f.bytes = old::HISTORY.to_vec();
    f.bytes.insert(4, b' ');
    rehash(&mut f);
    reject(&f, Fault::Corrupt);
    f.bytes.splice(4..4, std::iter::repeat_n(b' ', 1024));
    rehash(&mut f);
    reject(&f, Fault::Capacity);
}

#[test]
fn mismatched_report_ledger_alone_blocks_current_lookup() {
    struct LastReport<'a>(&'a Store, std::cell::Cell<bool>);
    impl ArchiveReader for LastReport<'_> {
        fn admission(&self, w: &WorkId) -> Result<Original<Admission>, Issue> {
            self.0.admission(w)
        }
        fn read(&self, s: &Source) -> Result<Original<Observation>, Issue> {
            let mut item = self.0.read(s)?;
            if s.position == 5 {
                item.ledger[0] ^= 1;
            }
            Ok(item)
        }
        fn current(&self, w: &WorkId) -> Result<Original<Artifact>, Issue> {
            self.1.set(true);
            self.0.current(w)
        }
    }
    let r = completed();
    let b = open(&r.capture());
    let source = LastReport(&r.store, std::cell::Cell::new(false));
    assert_eq!(b.audit(&source), Err(Fault::Foreign));
    assert_eq!(r.store.reads.get(), 5);
    assert!(!source.1.get());
}
