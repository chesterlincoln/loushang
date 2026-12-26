use loushang::harness::context::{Item, reduction::*};
use std::sync::Mutex;

type Row = Item<u8>;
fn request(items: &[Row]) -> Request<'_, u8> {
    Request {
        items,
        previous: None,
        target: 13,
        reason: "window",
        strategy: Strategy::Rolling { reserve: 4 },
        failure: FailurePolicy::Keep,
        overflow: OverflowPolicy::Report,
    }
}
fn history() -> Vec<Row> {
    let mut items = vec![
        Item::new("a", 1, 1),
        Item::new("b", 9, 2),
        Item::new("c", 4, 3),
        Item::new("d", 1, 4),
        Item::new("e", 2, 5),
        Item::new("f", 3, 6),
    ];
    items[1].group = Some("tool".into());
    items[2].group = Some("tool".into());
    items[3].group = Some("rules".into());
    items[4].group = Some("rules".into());
    items[4].pinned = true;
    items
}
fn values(items: &[&Row]) -> Vec<u8> {
    items.iter().map(|x| x.content).collect()
}
struct Fake(Mutex<Option<Result<Row, Failure>>>);
impl Reducer<u8> for Fake {
    async fn reduce(&self, _: Batch<'_, u8>) -> Result<Row, Failure> {
        self.0.lock().unwrap().take().expect("unexpected call")
    }
}
fn fake(item: Row) -> Fake {
    Fake(Mutex::new(Some(Ok(item))))
}
fn forbidden() -> Fake {
    Fake(Mutex::new(None))
}
struct Check;
impl Reducer<u8> for Check {
    async fn reduce(&self, b: Batch<'_, u8>) -> Result<Row, Failure> {
        assert_eq!(b.max_output, 4);
        assert_eq!(b.reason, "window");
        assert!(!b.cancel.is_cancelled());
        assert_eq!(b.previous.unwrap().content, 0);
        assert_eq!(values(b.items), [1, 2, 3]);
        Ok(Item::new("fresh", 3, 7))
    }
}
#[tokio::test]
async fn rolling_preserves_the_recent_suffix_and_excludes_every_pinned_group() {
    let items = history();
    let old = Item::new("old", 4, 0);
    let mut r = request(&items);
    r.previous = Some(&old);
    let Run::Ready(p) = Coordinator::default()
        .run(r, &Check, &Cancellation::new())
        .await
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(values(&p.kept), [4, 5, 6]);
    assert_eq!(values(&p.summarized), [1, 2, 3]);
    assert!(p.omitted.is_empty());
    assert_eq!(p.tokens, 9);
    assert!(matches!(p.prefix,Prefix::New(i) if i.content==7));
}
#[tokio::test]
async fn recent_reports_gaps_and_an_unchanged_input_is_not_summarized() {
    let items = history();
    let old = Item::new("old", 4, 0);
    let mut r = request(&items);
    r.previous = Some(&old);
    r.strategy = Strategy::Recent;
    let c = Coordinator::default();
    let stop = Cancellation::new();
    let Run::Ready(p) = c.run(r, &forbidden(), &stop).await.unwrap() else {
        panic!()
    };
    assert_eq!(values(&p.kept), [1, 4, 5, 6]);
    assert_eq!(values(&p.omitted), [2, 3]);
    assert!(p.summarized.is_empty());
    assert_eq!(p.tokens, 11);
    assert!(matches!(p.prefix,Prefix::Previous(v) if std::ptr::eq(v,&old)));
    let mut r = request(&items);
    r.target = 20;
    let Run::Ready(p) = c.run(r, &forbidden(), &stop).await.unwrap() else {
        panic!()
    };
    assert_eq!(p.kept.len(), 6);
    assert_eq!(p.tokens, 20);
    assert!(matches!(p.prefix, Prefix::None));
}
#[tokio::test]
async fn fail_before_reduction_and_after_counting_real_output() {
    let items = history();
    let c = Coordinator::default();
    let stop = Cancellation::new();
    let mut r = request(&items);
    r.target = 6;
    assert!(matches!(
        c.run(r, &forbidden(), &stop).await,
        Ok(Run::Overflow { required: 7 })
    ));
    let mut r = request(&items);
    r.overflow = OverflowPolicy::Raise;
    assert_eq!(
        c.run(r, &fake(Item::new("long", 8, 0)), &stop).await.err(),
        Some(Error::Overflow { required: 14 })
    );
    assert!(matches!(
        c.run(request(&items), &fake(Item::new("long", 5, 0)), &stop)
            .await,
        Ok(Run::Kept(Failure::OverReserve))
    ));
    let mut r = request(&items);
    r.failure = FailurePolicy::Raise;
    let fail = Fake(Mutex::new(Some(Err(Failure::Rejected))));
    assert_eq!(
        c.run(r, &fail, &stop).await.err(),
        Some(Error::Failed(Failure::Rejected))
    );
    assert_eq!(c.status(), Status::Idle);
    assert_eq!(items[1].content, 2);
}
#[tokio::test]
async fn collisions_and_invalid_summary_never_become_ready() {
    let items = history();
    let old = Item::new("old", 3, 0);
    let mut pinned = Item::new("new", 1, 0);
    pinned.pinned = true;
    let mut grouped = Item::new("new", 1, 0);
    grouped.group = Some("tool".into());
    for bad in [
        Item::new("d", 1, 0),
        Item::new("a", 1, 0),
        Item::new("old", 1, 0),
        Item::new("new", 0, 0),
        Item::new(" ", 2, 0),
        pinned,
        grouped,
    ] {
        let mut r = request(&items);
        r.previous = Some(&old);
        assert!(matches!(
            Coordinator::default()
                .run(r, &fake(bad), &Cancellation::new())
                .await,
            Ok(Run::Kept(Failure::InvalidSummary))
        ));
    }
    let mut r = request(&items);
    r.previous = Some(&items[0]);
    assert_eq!(
        Coordinator::default()
            .run(r, &forbidden(), &Cancellation::new())
            .await
            .err(),
        Some(Error::Invalid)
    );
}
#[tokio::test]
async fn previous_only_and_large_costs() {
    let old = Item::new("old", u64::MAX, 0);
    let mut r = request(&[]);
    r.previous = Some(&old);
    let c = Coordinator::default();
    let stop = Cancellation::new();
    let Run::Ready(p) = c
        .run(r, &fake(Item::new("new", 2, 0)), &stop)
        .await
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(p.tokens, 2);
    assert!(p.kept.is_empty());
    let mut items = [Item::new("must", u64::MAX, 1)];
    items[0].pinned = true;
    let mut r = request(&items);
    r.previous = Some(&old);
    r.strategy = Strategy::Recent;
    assert!(
        matches!(c.run(r,&forbidden(),&stop).await,Ok(Run::Overflow{required}) if required==2*u128::from(u64::MAX))
    );
}
struct Wait(Mutex<Option<Cancellation>>);
impl Reducer<u8> for Wait {
    async fn reduce(&self, b: Batch<'_, u8>) -> Result<Row, Failure> {
        *self.0.lock().unwrap() = Some(b.cancel);
        std::future::pending().await
    }
}
#[tokio::test]
async fn exclusive_wait_cancels_on_either_signal_and_on_drop() {
    let items = history();
    let c = Coordinator::default();
    for mode in 0..3 {
        let hold = Wait(Mutex::new(None));
        let cancel = Cancellation::new();
        let mut task = Box::pin(c.run(request(&items), &hold, &cancel));
        assert_eq!(c.status(), Status::Idle);
        tokio::select! {biased;_= &mut task=>panic!(),_=std::future::ready(())=>()}
        assert_eq!(c.status(), Status::Reducing);
        assert_eq!(
            c.run(request(&items), &forbidden(), &Cancellation::new())
                .await
                .err(),
            Some(Error::Busy)
        );
        let child = hold.0.lock().unwrap().take().unwrap();
        match mode {
            0 => drop(task),
            1 => {
                cancel.cancel();
                assert!(matches!(task.await, Ok(Run::Aborted)));
            }
            _ => {
                child.cancel();
                assert!(matches!(task.await, Ok(Run::Aborted)));
            }
        }
        assert_eq!(cancel.is_cancelled(), mode == 1);
        assert!(child.is_cancelled());
        assert_eq!(c.status(), Status::Idle);
    }
}
#[tokio::test]
async fn pre_cancel_and_callback_unwind_never_leave_a_slot_busy() {
    let c = std::sync::Arc::new(Coordinator::default());
    let cancel = Cancellation::new();
    cancel.cancel();
    assert!(matches!(
        c.run(request(&history()), &forbidden(), &cancel).await,
        Ok(Run::Aborted)
    ));
    let worker = c.clone();
    let error = tokio::spawn(async move {
        let _ = worker
            .run(request(&history()), &forbidden(), &Cancellation::new())
            .await;
    })
    .await
    .unwrap_err();
    assert!(error.is_panic());
    assert_eq!(c.status(), Status::Idle);
    assert!(matches!(
        c.run(
            request(&history()),
            &fake(Item::new("ok", 1, 0)),
            &Cancellation::new()
        )
        .await,
        Ok(Run::Ready(_))
    ));
}

#[tokio::test]
async fn no_summary_refuses_generation_and_invalid_inputs_fail_before_callbacks() {
    let c = Coordinator::default();
    let items = history();
    let cancel = Cancellation::new();
    assert!(matches!(
        c.run(request(&items), &NoSummary, &cancel).await,
        Ok(Run::Kept(Failure::Rejected))
    ));
    let mut r = request(&items);
    r.strategy = Strategy::Rolling { reserve: 0 };
    assert_eq!(
        c.run(r, &forbidden(), &cancel).await.err(),
        Some(Error::Invalid)
    );
    let mut r = request(&items);
    r.reason = " ";
    assert_eq!(
        c.run(r, &forbidden(), &cancel).await.err(),
        Some(Error::Invalid)
    );
    let bad = [Item::new("dup", 2, 0), Item::new("dup", 3, 4)];
    assert_eq!(
        c.run(request(&bad), &forbidden(), &cancel).await.err(),
        Some(Error::Source(loushang::harness::context::Error::Duplicate))
    );
}

struct Simultaneous(bool);
impl Reducer<u8> for Simultaneous {
    async fn reduce(&self, b: Batch<'_, u8>) -> Result<Row, Failure> {
        b.cancel.cancel();
        if self.0 {
            Ok(Item::new("fresh", 2, 0))
        } else {
            Err(Failure::Unavailable)
        }
    }
}
#[tokio::test]
async fn cancellation_in_the_returning_poll_precedes_success_or_failure() {
    let source = history();
    let control = Coordinator::default();
    let signal = Cancellation::new();
    for success in [true, false] {
        for policy in [FailurePolicy::Keep, FailurePolicy::Raise] {
            let mut r = request(&source);
            r.failure = policy;
            assert!(matches!(
                control.run(r, &Simultaneous(success), &signal).await,
                Ok(Run::Aborted)
            ));
            assert!(!signal.is_cancelled());
            assert_eq!(control.status(), Status::Idle);
        }
    }
}

struct VerifyGap;
impl Reducer<u8> for VerifyGap {
    async fn reduce(&self, b: Batch<'_, u8>) -> Result<Row, Failure> {
        assert_eq!(values(b.items), [1, 2, 3, 7]);
        Ok(Item::new("new", 4, 9))
    }
}
#[tokio::test]
async fn a_middle_pin_stays_local_and_does_not_hide_a_gap() {
    let mut source = history();
    source.insert(5, Item::new("g", 8, 7));
    let Run::Ready(p) = Coordinator::default()
        .run(request(&source), &VerifyGap, &Cancellation::new())
        .await
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(values(&p.kept), [4, 5, 6]);
    assert_eq!(values(&p.summarized), [1, 2, 3, 7]);
    assert_eq!(p.tokens, 10);
    assert!(p.omitted.is_empty());
}

#[tokio::test]
async fn a_busy_coordinator_does_not_cancel_another_call() {
    let items = history();
    let c = Coordinator::default();
    let hold = Wait(Mutex::new(None));
    let original = Cancellation::new();
    let mut task = Box::pin(c.run(request(&items), &hold, &original));
    tokio::select! {biased;_= &mut task=>panic!(),_=std::future::ready(())=>()}
    let other = Cancellation::new();
    other.cancel();
    assert_eq!(
        c.run(request(&items), &forbidden(), &other).await.err(),
        Some(Error::Busy)
    );
    assert!(!original.is_cancelled());
    assert_eq!(c.status(), Status::Reducing);
    drop(task);
    assert_eq!(c.status(), Status::Idle);
}

struct Rewrite<'a>(&'a Row);
impl Reducer<u8> for Rewrite<'_> {
    async fn reduce(&self, b: Batch<'_, u8>) -> Result<Row, Failure> {
        assert!(b.items.is_empty());
        assert!(std::ptr::eq(b.previous.unwrap(), self.0));
        Ok(Item::new("revision-two", b.max_output, self.0.content))
    }
}

#[tokio::test]
async fn only_previous_is_sent_when_no_source_needs_rolling() {
    let source = Item::new("revision-one", 24, 9);
    let mut r = request(&[]);
    r.previous = Some(&source);
    let Run::Ready(p) = Coordinator::default()
        .run(r, &Rewrite(&source), &Cancellation::new())
        .await
        .unwrap()
    else {
        panic!()
    };
    assert!(matches!(p.prefix,Prefix::New(x) if x.id=="revision-two"&&x.content==9));
    assert_eq!(p.tokens, 4);
    assert!(p.kept.is_empty() && p.omitted.is_empty() && p.summarized.is_empty());
}

#[tokio::test]
async fn extra_large_summary_is_counted_before_the_reserve_error() {
    let items = history();
    let c = Coordinator::default();
    let out = c
        .run(
            request(&items),
            &fake(Item::new("new", u64::MAX, 9)),
            &Cancellation::new(),
        )
        .await;
    assert!(matches!(out,Ok(Run::Overflow{required}) if required==u128::from(u64::MAX)+6));
}

#[tokio::test]
async fn recent_with_only_pins_can_exhaust_the_exact_budget() {
    let items = history();
    let mut r = request(&items);
    r.target = 3;
    r.strategy = Strategy::Recent;
    let Run::Ready(p) = Coordinator::default()
        .run(r, &NoSummary, &Cancellation::new())
        .await
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(values(&p.kept), [4, 5]);
    assert_eq!(values(&p.omitted), [1, 2, 3, 6]);
    assert_eq!(p.tokens, 3);
}

struct Pause {
    entered: tokio::sync::Notify,
    release: tokio::sync::Notify,
}
impl Reducer<u8> for Pause {
    async fn reduce(&self, _: Batch<'_, u8>) -> Result<Row, Failure> {
        self.entered.notify_one();
        self.release.notified().await;
        Ok(Item::new("new", 1, 8))
    }
}
#[tokio::test]
async fn concurrent_clients_cannot_start_a_second_generation() {
    use std::sync::Arc;
    let control = Arc::new(Coordinator::default());
    let pause = Arc::new(Pause {
        entered: tokio::sync::Notify::new(),
        release: tokio::sync::Notify::new(),
    });
    let active = control.clone();
    let worker = pause.clone();
    let task = tokio::spawn(async move {
        let items = history();
        assert!(matches!(
            active
                .run(request(&items), worker.as_ref(), &Cancellation::new())
                .await,
            Ok(Run::Ready(_))
        ));
    });
    pause.entered.notified().await;
    assert_eq!(control.status(), Status::Reducing);
    for _ in 0..20 {
        assert_eq!(
            control
                .run(request(&history()), &forbidden(), &Cancellation::new())
                .await
                .err(),
            Some(Error::Busy)
        );
    }
    pause.release.notify_one();
    task.await.unwrap();
    assert_eq!(control.status(), Status::Idle);
}
