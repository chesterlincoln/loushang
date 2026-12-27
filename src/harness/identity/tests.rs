use super::{allocate, during_outage};
use crate::{
    agent::Failure,
    harness::{Action, Binding, Error, Session, State, governance},
};
use std::cell::Cell;
use uuid::Uuid;

type Outcome = Result<[u8; 16], getrandom::Error>;
thread_local! {
    pub(super) static SOURCE: Cell<Option<Outcome>> = const { Cell::new(None) };
}

pub(super) fn with_source<T>(outcome: Outcome, operation: impl FnOnce() -> T) -> T {
    struct Restore(Option<Outcome>);
    impl Drop for Restore {
        fn drop(&mut self) {
            SOURCE.set(self.0);
        }
    }
    let _restore = Restore(SOURCE.replace(Some(outcome)));
    operation()
}

#[test]
fn session_and_governance_share_v4_but_report_their_own_error() {
    with_source(Ok([0xff; 16]), || {
        let expected = "ffffffff-ffff-4fff-bfff-ffffffffffff";
        assert_eq!(allocate().unwrap().to_string(), expected);
        assert_eq!(governance::new_operation().unwrap(), expected);
    });
    assert_eq!(during_outage(allocate), Err(Error::Io));
    assert!(matches!(
        during_outage(governance::new_operation),
        Err(Failure::Storage)
    ));
}

#[test]
fn unwinding_restores_the_prior_thread_local_source() {
    during_outage(|| {
        let result = std::panic::catch_unwind(|| {
            with_source(Ok([0; 16]), || panic!("end the nested override"));
        });
        assert!(result.is_err());
        assert_eq!(allocate(), Err(Error::Io));
    });
    assert!(SOURCE.get().is_none());
}

#[test]
fn a_repeated_interrupt_must_not_report_a_successful_recovery() {
    let mut writer = Session::replay(
        Binding {
            session: "orders".into(),
            workspace: "office".into(),
            model: "offline".into(),
            product: "shop".into(),
        },
        vec![],
    )
    .unwrap();
    let start = Action::Begin {
        prompt: "start".into(),
    };
    writer.apply("first", start.clone()).unwrap();
    let id = Uuid::from_u128(0x11111111_1111_4111_8111_111111111111);
    writer.apply(&id.to_string(), Action::Interrupt).unwrap();
    writer.apply("second", start).unwrap();
    let result = with_source(Ok(*id.as_bytes()), || writer.recover());
    assert_eq!(result, Err(Error::Conflict));
    assert_eq!(writer.state(), &State::Running);
    assert_eq!(writer.since(0).unwrap().len(), 3);
    writer.recover().unwrap();
    assert_eq!(writer.state(), &State::Idle);
    assert_eq!(writer.since(0).unwrap().len(), 4);
}
