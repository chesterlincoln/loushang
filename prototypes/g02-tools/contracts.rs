use consumer::{Counter, Review, pending};
use loushang::{
    agent::Failure,
    ai::Cancellation,
    harness::{
        Action, Error, Session, State,
        governance::{Run, call_key},
    },
};
use std::time::Duration;

#[tokio::test]
async fn visible_tool_still_requires_fresh_approval() {
    for name in ["archive", "bookmark"] {
        for allow in [false, true] {
            let mut product = Counter::new(name);
            let (home, mut session, call) = pending(&product).unwrap();
            let mut ui = Review(allow);
            let mut run = Run {
                session: &mut session,
                product: &mut product,
                ui: &mut ui,
                approval_timeout: Duration::from_secs(15),
            };
            let cancel = Cancellation::new();
            assert_eq!(run.handle(&call, &cancel).await.unwrap().failed, !allow);
            assert_eq!(
                run.handle(&call, &cancel).await.unwrap_err(),
                Failure::Policy
            );
            assert_eq!(product.effects, usize::from(allow));
            session
                .apply(
                    "end",
                    Action::Finish {
                        success: allow,
                        reason: "done".into(),
                    },
                )
                .unwrap();
            let binding = session.binding().clone();
            drop(session);
            let mut recovered = Session::open(home.path(), binding).unwrap();
            assert_eq!(recovered.state(), &State::Idle);
            assert!(matches!(recovered.take_execution(), Err(Error::State)));
            let history = recovered.since(0).unwrap();
            assert!(matches!(history[3].action, Action::Decide {approve, ..} if approve == allow));
            assert_eq!(
                history
                    .iter()
                    .filter(|e| matches!(e.action, Action::Result { failed: false, .. }))
                    .count(),
                usize::from(allow)
            );
            drop(recovered);
            home.close().unwrap();
        }
    }
}

#[tokio::test]
async fn withdrawn_or_replaced_before_review() {
    for name in ["archive", "bookmark"] {
        for restored in [false, true] {
            let mut product = Counter::new(name);
            let (_home, mut session, call) = pending(&product).unwrap();
            product.tool = None;
            assert!(call_key(&product, &call).is_none());
            if restored {
                product.tool = Some(name);
                product.revision = "v2";
            }
            let mut run = Run {
                session: &mut session,
                product: &mut product,
                ui: &mut Review(true),
                approval_timeout: Duration::from_secs(15),
            };
            assert_eq!(
                run.handle(&call, &Cancellation::new()).await.unwrap_err(),
                Failure::Policy
            );
            assert_eq!(product.effects, 0);
            assert_eq!(session.state(), &State::Idle);
            assert!(
                matches!(session.since(2).unwrap(), [entry] if matches!(entry.action, Action::Finish {success: false, ..}))
            );
        }
    }
}

#[tokio::test]
async fn cancelled_before_review() {
    let mut product = Counter::new("archive");
    let (_home, mut session, call) = pending(&product).unwrap();
    let token = Cancellation::new();
    token.cancel();
    let mut run = Run {
        session: &mut session,
        product: &mut product,
        ui: &mut Review(true),
        approval_timeout: Duration::from_secs(15),
    };
    assert_eq!(
        run.handle(&call, &token).await.unwrap_err(),
        Failure::Cancelled
    );
    assert_eq!(product.effects, 0);
    assert_eq!(session.state(), &State::Idle);
}
