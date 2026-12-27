use super::during_outage;
use crate::harness::{Action, Binding, Entry, Error, Session, State};
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;

fn approve() -> Action {
    Action::Decide {
        proposal: 3,
        approve: true,
        version: "v1".into(),
        now: 1,
    }
}

fn start(s: &mut Session, before: &State) {
    s.apply(
        "begin",
        Action::Begin {
            prompt: "保存".into(),
        },
    )
    .unwrap();
    if before == &State::Running {
        return;
    }
    s.apply(
        "reply",
        Action::Assistant {
            text: String::new(),
            calls: vec!["save".into()],
        },
    )
    .unwrap();
    s.apply(
        "offer",
        Action::Propose {
            call: "save".into(),
            summary: "保存".into(),
            version: "v1".into(),
            expires: 2,
        },
    )
    .unwrap();
    if matches!(before, State::Executing(_)) {
        assert!(s.apply("allow", approve()).unwrap().permits_execution());
    }
}

fn check_interruption(s: &mut Session, original: &[Entry], after: &State) {
    assert_eq!(s.state(), after);
    let log = s.since(0).unwrap();
    assert!(log.starts_with(original));
    assert_eq!(log.len(), original.len() + 1);
    let last = log.last().unwrap();
    assert_eq!(last.sequence, log.len() as u64);
    assert_eq!(last.action, Action::Interrupt);
    assert!(!last.op.is_empty());
    assert!(matches!(s.take_execution(), Err(Error::State)));
    assert_eq!(s.apply("late", approve()), Err(Error::State));
    for entry in original {
        let receipt = during_outage(|| s.apply(&entry.op, entry.action.clone())).unwrap();
        assert_eq!(receipt.sequence, entry.sequence);
        assert!(!receipt.fresh);
        assert!(!receipt.permits_execution());
    }
}

fn check_takeover(before: State, after: State) {
    let dir = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let binding = Binding {
        session: "handoff".into(),
        product: "editor".into(),
        workspace: "private".into(),
        model: "offline".into(),
    };
    let open = || Session::open(dir.path(), binding.clone());
    let inspect = || Session::inspect(dir.path(), &binding).unwrap().unwrap();
    let mut s = open().unwrap();
    start(&mut s, &before);
    assert_eq!(s.state(), &before);
    let original = s.since(0).unwrap().to_vec();

    assert_eq!(during_outage(|| s.recover()), Err(Error::Io));
    assert_eq!(s.state(), &before);
    assert_eq!(s.since(0).unwrap(), original);
    assert_eq!(during_outage(open).err(), Some(Error::Busy));
    drop(s);
    assert_eq!(during_outage(inspect).since(0).unwrap(), original);

    let mut other = binding.clone();
    other.model = "other".into();
    assert_eq!(
        during_outage(|| Session::open(dir.path(), other)).err(),
        Some(Error::Binding)
    );
    assert_eq!(during_outage(open).err(), Some(Error::Io));
    let unchanged = during_outage(inspect);
    assert_eq!(unchanged.state(), &before);
    assert_eq!(unchanged.since(0).unwrap(), original);

    let mut resumed = open().unwrap();
    let committed = resumed.since(0).unwrap().to_vec();
    check_interruption(&mut resumed, &original, &after);
    during_outage(|| resumed.recover()).unwrap();
    assert_eq!(resumed.state(), &after);
    assert_eq!(resumed.since(0).unwrap(), committed);
    drop(resumed);
    let reopened = during_outage(open).unwrap();
    assert_eq!(reopened.state(), &after);
    assert_eq!(reopened.since(0).unwrap(), committed);
}

#[test]
fn running_interrupted_once() {
    check_takeover(State::Running, State::Idle);
}

#[test]
fn pending_approval_invalidated_on_takeover() {
    check_takeover(State::Pending(3), State::Idle);
}

#[test]
fn execution_stays_unresolved_without_new_authority() {
    check_takeover(
        State::Executing("save".into()),
        State::Unresolved("save".into()),
    );
}
