use continuation::*;

const HERE: Scope = Scope {
    product: 1,
    workspace: 2,
    session: 3,
    branch: 4,
};
const FIRST: Input = Input {
    scope: HERE,
    actor: 7,
    id: 1,
    parent: 0,
    goal: 1,
    work_id: WorkId(18),
    binding: 4,
    content: "查明失败原因",
};
const NEXT: Input = Input {
    id: 2,
    parent: 1,
    content: "修复",
    ..FIRST
};
const EDIT: Proposal = Proposal {
    scope: HERE,
    input: 1,
    call: 7,
    fingerprint: 34,
    expires: 100,
};

fn waiting() -> (Session, Writer) {
    let mut s = Session::open(HERE);
    let w = s.attach(7).unwrap();
    assert_eq!(s.submit(w, FIRST), Ok(true));
    s.propose(w, EDIT).unwrap();
    (s, w)
}

#[test]
fn replay_after_handover_never_grants_control_or_changes_history() {
    let (mut s, old) = waiting();
    let w = s.attach(7).unwrap();
    assert_eq!(s.phase(), Phase::Ready);
    assert_eq!(s.submit(old, FIRST), Err(Error::Denied));
    assert_eq!(s.decide(w, EDIT, true, 34, 30), Err(Error::Stale));
    assert_eq!(s.propose(w, EDIT), Err(Error::Conflict));
    assert_eq!(s.submit(w, FIRST), Ok(false));
    for altered in [
        Input {
            binding: 5,
            ..FIRST
        },
        Input { goal: 2, ..FIRST },
        Input {
            work_id: WorkId(19),
            ..FIRST
        },
        Input { parent: 2, ..FIRST },
        Input {
            content: "不同内容",
            ..FIRST
        },
    ] {
        assert_eq!(s.submit(w, altered), Err(Error::Conflict));
    }
    assert_eq!(
        s.submit(
            w,
            Input {
                scope: Scope { branch: 8, ..HERE },
                ..FIRST
            }
        ),
        Err(Error::Denied)
    );
    assert_eq!(s.submit(w, Input { actor: 8, ..FIRST }), Err(Error::Denied));
    assert_eq!(s.submit(w, Input { parent: 0, ..NEXT }), Err(Error::Stale));
    assert_eq!(s.submit(w, NEXT), Ok(true));
    assert_eq!(s.submit(w, FIRST), Ok(false));
    assert_eq!(s.head(), 2);
}

#[test]
fn cancel_refuse_expire_revoke_and_change_consume_the_proposal() {
    for route in 0..6 {
        let (mut s, w) = waiting();
        match route {
            0 => s.decide(w, EDIT, false, 34, 1).unwrap(),
            1 => s.cancel(w, EDIT).unwrap(),
            2 => assert_eq!(s.decide(w, EDIT, true, 34, 100), Err(Error::Stale)),
            3 => assert_eq!(s.decide(w, EDIT, true, 35, 1), Err(Error::Stale)),
            4 => s.revoke(),
            _ => s.recover(),
        }
        assert_eq!(s.phase(), Phase::Ready);
        assert!(s.decide(w, EDIT, true, 34, 1).is_err());
        assert_eq!(s.result(7), None);
        let current = s.attach(7).unwrap();
        assert_eq!(s.propose(current, EDIT), Err(Error::Conflict));
        s.propose(current, Proposal { call: 8, ..EDIT }).unwrap();
    }
}

#[test]
fn cancel_in_flight_waits_for_the_actual_outcome() {
    let (mut s, w) = waiting();
    s.decide(w, EDIT, true, 34, 99).unwrap();
    assert_eq!(s.phase(), Phase::Intent(EDIT));
    assert_eq!(s.decide(w, EDIT, true, 34, 99), Err(Error::Stale));
    let next = s.attach(7).unwrap();
    assert_eq!(s.cancel(w, EDIT), Err(Error::Denied));
    assert_eq!(
        s.cancel(next, Proposal { call: 8, ..EDIT }),
        Err(Error::Stale)
    );
    s.cancel(next, EDIT).unwrap();
    assert_eq!(s.phase(), Phase::Stopping(EDIT));
    assert_eq!(s.submit(next, NEXT), Err(Error::Busy));
    s.settle(EDIT, Some(Outcome::Completed)).unwrap();
    s.recover();
    assert_eq!(s.settle(EDIT, Some(Outcome::Failed)), Err(Error::Stale));
    assert_eq!(s.result(7), Some(Outcome::Completed));
}

#[test]
fn uncertain_result_requires_exact_owner_evidence() {
    for outcome in [
        Outcome::Completed,
        Outcome::Failed,
        Outcome::Disposed,
        Outcome::NotStarted,
    ] {
        let (mut s, w) = waiting();
        s.decide(w, EDIT, true, 34, 20).unwrap();
        s.recover();
        let current = s.attach(7).unwrap();
        assert_eq!(s.submit(current, FIRST), Ok(false));
        assert_eq!(s.settle(EDIT, None), Err(Error::Unknown));
        assert_eq!(
            s.settle(
                Proposal {
                    fingerprint: 30,
                    ..EDIT
                },
                Some(outcome)
            ),
            Err(Error::Stale)
        );
        assert_eq!(s.phase(), Phase::Unknown(EDIT));
        assert_eq!(s.submit(current, NEXT), Err(Error::Busy));
        assert_eq!(
            s.propose(current, Proposal { call: 8, ..EDIT }),
            Err(Error::Busy)
        );
        s.settle(EDIT, Some(outcome)).unwrap();
        assert_eq!(s.result(7), Some(outcome));
        assert_eq!(s.propose(current, EDIT), Err(Error::Conflict));
        assert_eq!(s.submit(current, NEXT), Ok(true));
    }
}

const WORK: Work = Work {
    product: 1,
    workspace: 2,
    goal: 1,
    work_id: WorkId(18),
    method: 3,
};
const WRITE: Source = Source(HERE, 1);
const VERIFY: Source = Source(Scope { session: 8, ..HERE }, 1);
const EDITED: Fact = Fact {
    work: WORK,
    actor: 7,
    artifact: 42,
    action: Action::Changed,
};
const CHECKED: Fact = Fact {
    actor: 8,
    action: Action::Checked(WRITE, true),
    ..EDITED
};

#[test]
fn unrelated_and_self_approved_records_cannot_establish_delivery() {
    let mut r = Record::new(WORK);
    let mut facts = Sources::from([(WRITE, EDITED), (VERIFY, CHECKED)]);
    assert_eq!(r.assess(&facts, Some(42)), Status::Open);
    assert_eq!(r.accept(VERIFY, &facts), Err(Error::Stale));
    r.accept(WRITE, &facts).unwrap();
    for fact in [
        Fact {
            actor: 7,
            ..CHECKED
        },
        Fact {
            work: Work { goal: 9, ..WORK },
            ..CHECKED
        },
        Fact {
            work: Work { method: 8, ..WORK },
            ..CHECKED
        },
    ] {
        facts.insert(VERIFY, fact);
        assert_eq!(r.accept(VERIFY, &facts), Err(Error::Denied));
    }
    let other = Source(
        Scope {
            workspace: 10,
            ..HERE
        },
        1,
    );
    facts.insert(other, CHECKED);
    assert_eq!(r.accept(other, &facts), Err(Error::Denied));
    facts.insert(
        VERIFY,
        Fact {
            artifact: 41,
            ..CHECKED
        },
    );
    assert_eq!(r.accept(VERIFY, &facts), Err(Error::Stale));
    assert_eq!(r.assess(&facts, Some(42)), Status::Changed);
}

#[test]
fn replay_rechecks_sources_and_later_failures_supersede_earlier_checks() {
    let mut r = Record::new(WORK);
    let mut facts = Sources::from([(WRITE, EDITED), (VERIFY, CHECKED)]);
    r.accept(WRITE, &facts).unwrap();
    r.accept(VERIFY, &facts).unwrap();
    assert_eq!(r.assess(&facts, Some(42)), Status::Verified);
    assert_eq!(r.assess(&facts, None), Status::Unknown);
    assert_eq!(r.assess(&facts, Some(43)), Status::Stale);
    facts.remove(&WRITE);
    assert_eq!(r.assess(&facts, Some(42)), Status::Unknown);
    facts.insert(WRITE, Fact { actor: 9, ..EDITED });
    assert_eq!(r.accept(WRITE, &facts), Err(Error::Conflict));
    assert_eq!(r.assess(&facts, Some(42)), Status::Unknown);
    facts.insert(WRITE, EDITED);
    let retry = Source(VERIFY.0, 2);
    facts.insert(
        retry,
        Fact {
            action: Action::Checked(WRITE, false),
            ..CHECKED
        },
    );
    r.accept(retry, &facts).unwrap();
    assert_eq!(r.accept(VERIFY, &facts), Ok(false));
    assert_eq!(r.assess(&facts, Some(42)), Status::Failed);
    let changed = Source(HERE, 3);
    facts.insert(changed, EDITED);
    r.accept(changed, &facts).unwrap();
    let old_check = Source(VERIFY.0, 3);
    facts.insert(old_check, CHECKED);
    assert_eq!(r.accept(old_check, &facts), Err(Error::Stale));
    assert_eq!(r.assess(&facts, Some(42)), Status::Changed);
}

#[test]
fn partial_storage_is_not_proof_of_absence() {
    let (mut session, writer) = waiting();
    session.decide(writer, EDIT, true, 34, 3).unwrap();
    session.incomplete_read();
    session.recover();
    assert_eq!(session.attach(7), Err(Error::Unknown));
    assert_eq!(session.submit(writer, NEXT), Err(Error::Denied));
    assert_eq!(
        session.settle(EDIT, Some(Outcome::NotStarted)),
        Err(Error::Unknown)
    );
    assert_eq!(session.phase(), Phase::Unknown(EDIT));
    assert_eq!(session.head(), FIRST.id);
}

#[test]
fn separate_work_under_the_same_goal_needs_its_own_evidence() {
    let facts = Sources::from([(WRITE, EDITED), (VERIFY, CHECKED)]);
    let mut original = Record::new(WORK);
    original.accept(WRITE, &facts).unwrap();
    original.accept(VERIFY, &facts).unwrap();
    assert_eq!(original.assess(&facts, Some(42)), Status::Verified);
    let mut another = Record::new(Work {
        work_id: WorkId(19),
        ..WORK
    });
    assert_eq!(another.accept(WRITE, &facts), Err(Error::Denied));
    assert_eq!(another.accept(VERIFY, &facts), Err(Error::Denied));
    assert_eq!(another.assess(&facts, Some(42)), Status::Open);
}

#[test]
fn input_identity_is_independent_of_commit_order() {
    let mut s = Session::open(HERE);
    let w = s.attach(7).unwrap();
    assert!(s.history_complete());
    let first = Input { id: 98, ..FIRST };
    assert_eq!(s.submit(w, first), Ok(true));
    assert_eq!(s.submit(w, Input { parent: 98, ..NEXT }), Ok(true));
    assert_eq!(s.submit(w, first), Ok(false));
    assert_eq!(s.head(), 2);
    s.incomplete_read();
    assert!(!s.history_complete());
    assert_eq!(s.phase(), Phase::Ready);
    assert_eq!(s.attach(7), Err(Error::Unknown));
}

#[test]
fn any_contributor_is_excluded_from_independent_review() {
    let mut r = Record::new(WORK);
    let next = Source(HERE, 4);
    let check = Fact {
        actor: 7,
        action: Action::Checked(next, true),
        ..CHECKED
    };
    let mut facts = Sources::from([
        (WRITE, EDITED),
        (
            next,
            Fact {
                actor: 12,
                ..EDITED
            },
        ),
        (VERIFY, check),
    ]);
    r.accept(WRITE, &facts).unwrap();
    r.accept(next, &facts).unwrap();
    assert_eq!(r.accept(VERIFY, &facts), Err(Error::Denied));
    assert_eq!(r.assess(&facts, Some(42)), Status::Changed);
    facts.insert(VERIFY, Fact { actor: 8, ..check });
    assert_eq!(r.accept(VERIFY, &facts), Ok(true));
    assert_eq!(r.assess(&facts, Some(42)), Status::Verified);
}

#[test]
fn an_unseen_older_source_cannot_reverse_a_confirmed_result() {
    let later = Source(HERE, 4);
    let earlier = Source(HERE, 3);
    let facts = Sources::from([
        (WRITE, EDITED),
        (later, CHECKED),
        (
            earlier,
            Fact {
                action: Action::Checked(WRITE, false),
                ..CHECKED
            },
        ),
    ]);
    let mut r = Record::new(WORK);
    r.accept(WRITE, &facts).unwrap();
    r.accept(later, &facts).unwrap();
    assert_eq!(r.assess(&facts, Some(42)), Status::Verified);
    assert_eq!(r.accept(earlier, &facts), Err(Error::Stale));
    assert_eq!(r.assess(&facts, Some(42)), Status::Verified);
}
