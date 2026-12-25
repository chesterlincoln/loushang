use loushang::apphost::*;

#[tokio::test]
async fn observer_cannot_mutate_and_takeover_invalidates_the_offer() {
    let host = App::demo();
    let a = host.take_control().unwrap();
    let observer = host.observer();
    assert_eq!(observer.send("op", "edit"), Err(Error::Denied));
    assert_eq!(a.send("op", "edit"), Ok(true));
    let view = observer.view(0).unwrap();
    let Phase::Pending(id) = view.phase else {
        panic!()
    };
    assert!(!view.owner);
    assert_eq!(observer.approve(id, true), Err(Error::Denied));
    assert_eq!(observer.cancel(), Err(Error::Denied));
    let b = host.take_control().unwrap();
    assert_eq!(a.approve(id, true), Err(Error::Denied));
    assert_eq!(b.approve(id, true), Err(Error::Stale));
    let next = b.view(view.cursor).unwrap();
    assert!(!next.lines.is_empty());
    assert_eq!(next.lines.last().unwrap().sequence, next.cursor);
    assert!(next.lines.iter().any(|l| l.kind == "stop"));
    assert!(next.lines.iter().all(|l| l.sequence > view.cursor));
    assert!(next.preview.is_none());
    assert!(b.view(next.cursor + 1).is_err());
    host.shutdown().await.unwrap();
    assert_eq!(b.send("again", "hello"), Err(Error::Closed));
}
#[tokio::test]
async fn idempotent_inputs_and_refusal_are_not_reissued() {
    let host = App::demo();
    let c = host.take_control().unwrap();
    assert!(c.send("first", "repair").unwrap());
    assert_eq!(c.send("second", "later"), Err(Error::Busy));
    assert!(!c.send("first", "repair").unwrap());
    assert_eq!(c.send("first", "other"), Err(Error::Conflict));
    let Phase::Pending(id) = c.view(0).unwrap().phase else {
        panic!()
    };
    assert!(c.approve(id, false).unwrap());
    let before = c.view(0).unwrap();
    assert_eq!(
        before.lines.iter().filter(|l| l.kind == "decision").count(),
        1
    );
    assert!(!c.approve(id, false).unwrap());
    assert_eq!(c.approve(id, true), Err(Error::Conflict));
    assert!(!c.send("first", "repair").unwrap());
    assert!(c.view(before.cursor).unwrap().lines.is_empty());
    assert!(c.send("second", "later").unwrap());
    let Phase::Pending(pending) = c.view(0).unwrap().phase else {
        panic!()
    };
    c.cancel().unwrap();
    assert_eq!(c.approve(pending, true), Err(Error::Stale));
    let cancelled = c.view(pending).unwrap();
    assert_eq!(cancelled.phase, Phase::Idle);
    assert_eq!(cancelled.lines.len(), 1);
    assert_eq!(cancelled.lines[0].kind, "stop");
    assert_eq!(cancelled.cursor, pending + 1);
    assert!(c.send("third", "retry").unwrap());
    host.shutdown().await.unwrap();
}

#[tokio::test]
async fn one_authorized_effect_despite_repeated_delivery() {
    let host = App::demo();
    let c = host.take_control().unwrap();
    assert!(c.send("op", "please edit").unwrap());
    let Phase::Pending(id) = c.view(0).unwrap().phase else {
        panic!()
    };
    assert!(c.approve(id, true).unwrap());
    let cursor = c.view(0).unwrap().cursor;
    assert!(!c.approve(id, true).unwrap());
    assert!(!c.send("op", "please edit").unwrap());
    assert!(c.view(cursor).unwrap().lines.is_empty());
    let all = c.view(0).unwrap();
    assert_eq!(
        all.lines
            .iter()
            .filter(|l| l.kind == "decision" && l.text == "已批准")
            .count(),
        1
    );
    host.shutdown().await.unwrap();
}
