use loushang::harness::{Action::*, Binding, Error, SessionDirectory, State};
use std::os::unix::fs::PermissionsExt;

// A rejected proposal or decision must not consume its operation key,
// advance the head, or discard the second call.
#[test]
fn rejected_actions_leave_the_batch_and_identifiers_intact() {
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let mut s = SessionDirectory::scan(root.path())
        .unwrap()
        .create(Binding {
            session: "one".into(),
            workspace: "local".into(),
            product: "notes".into(),
            model: "offline".into(),
        })
        .unwrap();
    let longest = "a".repeat(256);
    let begin = Begin {
        prompt: "edit".into(),
    };
    assert_eq!(s.apply("", begin.clone()), Err(Error::Invalid));
    assert_eq!(
        s.apply(&"a".repeat(257), begin.clone()),
        Err(Error::Invalid)
    );
    assert_eq!(s.apply(&longest, begin.clone()).unwrap().sequence, 1);
    s.apply(
        "batch",
        Assistant {
            text: String::new(),
            calls: vec!["first".into(), "second".into()],
        },
    )
    .unwrap();
    for (version, summary, expires) in [("", "edit", 5), ("v1", " ", 5), ("v1", "edit", 0)] {
        assert_eq!(
            s.apply(
                "propose",
                Propose {
                    call: "first".into(),
                    version: version.into(),
                    summary: summary.into(),
                    expires
                }
            ),
            Err(Error::State)
        );
        assert_eq!(s.state(), &State::Running);
        assert!(s.since(2).unwrap().is_empty());
    }
    s.apply(
        "propose",
        Propose {
            call: "first".into(),
            version: "v1".into(),
            summary: "edit".into(),
            expires: 1,
        },
    )
    .unwrap();
    for approve in [true, false] {
        assert_eq!(
            s.apply(
                "reply",
                Decide {
                    proposal: 2,
                    approve,
                    version: "v1".into(),
                    now: 2
                }
            ),
            Err(Error::State)
        );
        assert_eq!(s.state(), &State::Pending(3));
        assert!(s.since(3).unwrap().is_empty());
    }
    let valid = Decide {
        proposal: 3,
        approve: true,
        version: "v1".into(),
        now: 0,
    };
    let granted = s.apply("reply", valid.clone()).unwrap();
    assert!(granted.permits_execution());
    let old = s.apply("reply", valid).unwrap();
    assert_eq!(old.sequence, granted.sequence);
    assert!(!old.permits_execution());
    assert!(!old.fresh);
    s.apply(
        "complete",
        Result {
            call: "first".into(),
            content: "done".into(),
            failed: false,
        },
    )
    .unwrap();
    let finish = Finish {
        success: true,
        reason: "complete".into(),
    };
    assert_eq!(s.apply("finish", finish.clone()), Err(Error::State));
    s.apply(
        "inspect",
        Observe {
            call: "second".into(),
            content: "same".into(),
            failed: false,
        },
    )
    .unwrap();
    assert_eq!(s.apply("finish", finish).unwrap().sequence, 7);
    assert_eq!(s.state(), &State::Idle);
    let old = s.apply(&longest, begin).unwrap();
    assert_eq!(old.sequence, 1);
    assert!(!old.fresh);
}
