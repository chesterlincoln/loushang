use loushang::harness::{
    Action::{self, *},
    Binding, Error, Session, State,
};

fn binding() -> Binding {
    Binding {
        session: "s".into(),
        product: "desk".into(),
        workspace: "root".into(),
        model: "provider:endpoint:model".into(),
    }
}
fn begin() -> Action {
    Begin {
        prompt: "write".into(),
    }
}
fn proposal() -> Action {
    Propose {
        call: "a".into(),
        summary: "change".into(),
        version: "base".into(),
        expires: 100,
    }
}
fn awaiting() -> Session {
    let mut s = Session::memory(binding());
    s.apply("1", begin()).unwrap();
    s.apply(
        "2",
        Assistant {
            text: "update".into(),
            calls: vec!["a".into()],
        },
    )
    .unwrap();
    s.apply("3", proposal()).unwrap();
    s
}
fn decision(approve: bool, version: &str, now: u64) -> Action {
    Decide {
        proposal: 3,
        approve,
        version: version.into(),
        now,
    }
}
#[test]
fn expired_and_stale_approvals_do_not_advance() {
    let mut s = awaiting();
    assert_eq!(
        s.apply("x", decision(true, "base", 100)),
        Err(Error::Expired)
    );
    assert_eq!(
        s.apply("x", decision(true, "edited", 10)),
        Err(Error::Stale)
    );
    assert_eq!(s.state(), &State::Pending(3));
    assert!(s.since(3).unwrap().is_empty());
    assert_eq!(s.since(4), Err(Error::Invalid));
    s.apply("no", decision(false, "base", 110)).unwrap();
    assert_eq!(s.state(), &State::Running);
    assert!(s.apply("yes", decision(true, "base", 10)).is_err());
}
#[test]
fn unknown_effect_blocks_new_work_and_old_permissions() {
    let mut s = awaiting();
    let action = decision(true, "base", 20);
    assert!(s.apply("approve", action.clone()).unwrap().fresh);
    assert!(s.apply("begin", begin()).is_err());
    s.recover().unwrap();
    assert_eq!(s.state(), &State::Unresolved("a".into()));
    assert!(!s.apply("approve", action).unwrap().fresh);
    assert_eq!(s.apply("approve", begin()), Err(Error::Conflict));
    assert!(s.apply("new", begin()).is_err());
    s.recover().unwrap();
    s.apply(
        "resolve",
        Resolve {
            note: "verified".into(),
        },
    )
    .unwrap();
    assert_eq!(s.since(4).unwrap().len(), 2);
    assert_eq!(s.state(), &State::Idle);
    s.apply("new", begin()).unwrap();
}
#[test]
fn recovery_before_intent_never_revives_pending() {
    let mut s = awaiting();
    s.recover().unwrap();
    assert_eq!(s.state(), &State::Idle);
    assert_eq!(
        s.apply("late", decision(true, "base", 20)),
        Err(Error::State)
    );
    assert!(!s.apply("3", proposal()).unwrap().fresh);
    assert_eq!(s.state(), &State::Idle);
}
#[test]
fn recorded_result_survives_replay_and_blocks_duplicate_ids() {
    let mut s = awaiting();
    s.apply("yes", decision(true, "base", 10)).unwrap();
    let done = Result {
        call: "a".into(),
        content: "ok".into(),
        failed: false,
    };
    s.apply("result", done.clone()).unwrap();
    s.recover().unwrap();
    assert_eq!(s.state(), &State::Idle);
    assert!(!s.apply("result", done).unwrap().fresh);
    s.apply("new", begin()).unwrap();
    assert_eq!(
        s.apply(
            "bad",
            Assistant {
                text: "again".into(),
                calls: vec!["a".into()]
            }
        ),
        Err(Error::Conflict)
    );
}

#[test]
fn a_fresh_refusal_is_not_an_execution_permit() {
    let mut s = awaiting();
    let r = s.apply("deny", decision(false, "base", 12)).unwrap();
    assert!(r.fresh);
    assert!(!r.permits_execution());
    let mut s = awaiting();
    let yes = decision(true, "base", 30);
    assert!(s.apply("allow", yes.clone()).unwrap().permits_execution());
    assert!(!s.apply("allow", yes).unwrap().permits_execution());
}
