mod host;
use host::*;
use loushang::agent::Failure;
use loushang::harness::{
    Action,
    Disposition::{Failed, NotStarted, Succeeded},
    Error,
    custody::{Custody, Right},
    execution_audit::Fact::*,
    governance::{approval::Impact, call_key},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[tokio::test]
async fn only_the_original_executor_records_facts_in_order() {
    let home = tempfile::tempdir().unwrap();
    let mut h = Host::new(home.path()).unwrap();
    let revoked = Arc::new(AtomicBool::new(false));
    let flag = revoked.clone();
    let (book, admission) = Custody::reserve(h.site.clone(), &h.proposal, &h.gate, move |right| {
        right != Right::Record || !flag.load(Ordering::Acquire)
    })
    .unwrap();
    let other = tempfile::tempfile().unwrap();
    assert!(matches!(book.recorder(other), Err(Error::Denied)));
    let w = book.recorder(h.owner().unwrap()).unwrap();
    assert_eq!(w.started(), Err(Error::State));
    let mut product = ProductPort::default();
    assert_eq!(
        run(admission, &mut h.writer, &mut h.ui, &h.call, &mut product)
            .await
            .unwrap_err(),
        Failure::Unresolved
    );
    assert_eq!(w.facts().unwrap(), [Reserved, Dispatched]);
    assert_eq!(w.not_delivered(), Err(Error::Busy));
    assert_eq!(w.cleaned(), Err(Error::State));
    w.started().unwrap();
    assert_eq!(w.rejected(), Err(Error::State));
    assert_eq!(w.finished(NotStarted), Err(Error::Invalid));
    w.finished(Succeeded).unwrap();
    revoked.store(true, Ordering::Release);
    assert_eq!(w.cleaned(), Err(Error::Denied));
    assert!(matches!(w.facts(), Err(Error::Denied)));
    revoked.store(false, Ordering::Release);
    w.cleaned().unwrap();
    assert_eq!(w.cleaned(), Err(Error::State));
    assert_eq!(
        w.facts().unwrap(),
        [Reserved, Dispatched, Started, Finished(Succeeded), Cleaned]
    );
}

#[tokio::test]
async fn pre_handoff_takeover_and_post_handoff_refusal_are_distinct() {
    for takeover in [true, false] {
        let home = tempfile::tempdir().unwrap();
        let mut h = Host::new(home.path()).unwrap();
        h.ui.takeover = takeover;
        let (book, permit) =
            Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
        assert!(matches!(
            Custody::open(h.site.clone(), h.proposal.job.clone(), |_| true),
            Err(Error::Busy)
        ));
        let mut product = ProductPort::default();
        assert_eq!(
            run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product)
                .await
                .unwrap_err(),
            Failure::Unresolved
        );
        assert_eq!(product.deliveries, usize::from(!takeover));
        let owner = h.owner().unwrap();
        if takeover {
            assert_eq!(
                book.recorder(h.owner().unwrap()).unwrap().not_delivered(),
                Err(Error::Busy)
            );
        }
        drop(h.writer);
        drop(book);
        let mut wrong = h.proposal.job.clone();
        wrong.plan = "other".into();
        assert!(matches!(
            Custody::open(h.site.clone(), wrong, |_| true),
            Err(Error::Stale)
        ));
        let reopened = Custody::open(h.site.clone(), h.proposal.job.clone(), |r| {
            r == Right::Record
        })
        .unwrap();
        let w = reopened.recorder(owner).unwrap();
        if takeover {
            assert_eq!(w.rejected(), Err(Error::State));
            w.not_delivered().unwrap();
            w.cleaned().unwrap();
            assert_eq!(
                w.facts().unwrap(),
                [Reserved, Finished(NotStarted), Cleaned]
            );
        } else {
            assert_eq!(w.not_delivered(), Err(Error::State));
            w.rejected().unwrap();
            w.cleaned().unwrap();
            assert_eq!(
                w.facts().unwrap(),
                [Reserved, Dispatched, Finished(NotStarted), Cleaned]
            );
        }
    }
}

#[tokio::test]
async fn no_online_result_until_original_cleanup() {
    for (clean, outcome) in [(true, Succeeded), (false, Succeeded), (true, Failed)] {
        let home = tempfile::tempdir().unwrap();
        let mut h = Host::new(home.path()).unwrap();
        let (book, permit) =
            Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
        let w = book.recorder(h.owner().unwrap()).unwrap();
        let job = || {
            w.started().map_err(|_| Failure::Unresolved)?;
            w.finished(outcome).map_err(|_| Failure::Unresolved)?;
            if clean {
                w.cleaned().map_err(|_| Failure::Unresolved)?;
            }
            Ok(())
        };
        let mut product = ProductPort {
            worker: Some(&job),
            ..Default::default()
        };
        let result = run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product).await;
        assert_eq!(product.deliveries, 1);
        let mut expected = vec![Reserved, Dispatched, Started, Finished(outcome)];
        if clean {
            expected.push(Cleaned);
        }
        assert_eq!(w.facts().unwrap(), expected);
        if clean && outcome == Succeeded {
            assert!(!result.unwrap().failed);
            assert!(matches!(
                h.writer.since(4).unwrap()[0].action,
                loushang::harness::Action::Result { failed: false, .. }
            ));
        } else {
            assert_eq!(result.unwrap_err(), Failure::Unresolved);
            assert!(h.writer.since(4).unwrap().is_empty());
        }
    }
}

#[tokio::test]
async fn queue_drift_and_refusal_never_issue_a_report() {
    for drift in [false, true] {
        let home = tempfile::tempdir().unwrap();
        let mut h = Host::new(home.path()).unwrap();
        h.ui.approve = false;
        if drift {
            h.proposal.job.base.inputs.as_mut().unwrap().digest[0] ^= 1;
        }
        let (book, permit) =
            Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
        let mut product = ProductPort::default();
        let result = run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product).await;
        if drift {
            assert_eq!(result.unwrap_err(), Failure::Storage);
        } else {
            assert!(result.unwrap().failed);
        }
        assert!(matches!(
            book.recorder(h.owner().unwrap()).unwrap().facts(),
            Err(Error::State)
        ));
        assert_eq!(product.deliveries, 0);
    }
}

#[tokio::test]
async fn no_writes_without_current_authority() {
    let home = tempfile::tempdir().unwrap();
    let mut h = Host::new(home.path()).unwrap();
    let denied = Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |r| r != Right::Record);
    assert!(matches!(denied, Err(Error::Denied)));
    let (book, permit) = Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
    let mut product = ProductPort::default();
    let _ = run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product).await;
    assert_eq!(product.deliveries, 1);
    assert!(matches!(h.writer.take_execution(), Err(Error::State)));
    drop(book);
    assert!(matches!(
        Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true),
        Err(Error::Conflict)
    ));
    assert!(matches!(
        Custody::open(h.site.clone(), h.proposal.job.clone(), |_| false),
        Err(Error::Denied)
    ));
    let read_only =
        Custody::open(h.site.clone(), h.proposal.job.clone(), |r| r == Right::Read).unwrap();
    assert!(matches!(
        read_only.recorder(h.owner().unwrap()),
        Err(Error::Denied)
    ));
}

#[tokio::test]
async fn first_permissions_drift() {
    let home = tempfile::tempdir().unwrap();
    let mut h = Host::new(home.path()).unwrap();
    let (book, permit) = Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
    let w = book.recorder(h.owner().unwrap()).unwrap();
    let execute = || complete(&w);
    let change = |impact: &mut Impact| {
        assert_eq!(impact.target, h.proposal.impact.target);
        impact.permissions = "写入和移除".into();
    };
    let mut product = ProductPort {
        worker: Some(&execute),
        change: Some(&change),
        ..Default::default()
    };
    assert_eq!(
        call_key(&product, &h.call).as_ref(),
        Some(&h.proposal.job.call)
    );
    let result = run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product).await;
    assert_eq!(product.deliveries, 0);
    assert_eq!(result.unwrap_err(), Failure::Policy);
    assert!(!h.ui.reviewed.is_cancelled());
    assert!(
        h.writer
            .since(2)
            .unwrap()
            .iter()
            .all(|e| matches!(e.action, Action::Finish { .. }))
    );
    assert_eq!(w.facts(), Err(Error::State));
}

#[tokio::test]
async fn version_summary_and_key_are_part_of_registration() {
    for field in ["version", "summary", "key"] {
        let home = tempfile::tempdir().unwrap();
        let mut h = Host::new(home.path()).unwrap();
        let mut product = ProductPort::default();
        match field {
            "version" => product.version = Some("two"),
            "summary" => h.proposal.summary = "打包".into(),
            _ => {
                let mut other = h.call.clone();
                other.id.push('2');
                h.proposal.job.call = call_key(&product, &other).unwrap();
            }
        }
        let (book, permit) =
            Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).unwrap();
        let result = run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product).await;
        assert_eq!(result.unwrap_err(), Failure::Policy);
        assert_eq!(product.deliveries, 0);
        assert!(!h.ui.reviewed.is_cancelled());
        assert_eq!(
            book.recorder(h.owner().unwrap()).unwrap().facts(),
            Err(Error::State)
        );
    }
}

fn access_after(ui: &Desk, change: &'static str) -> impl Fn(Right) -> bool + use<> {
    let reviewed = ui.reviewed.clone();
    let notified = ui.notified.clone();
    move |right| match (change, right) {
        ("record", Right::Record) => !reviewed.is_cancelled(),
        ("admit", Right::Admit) => !notified.is_cancelled(),
        _ => true,
    }
}

#[tokio::test]
async fn approval_does_not_override_late_changes() {
    for change in ["parameters", "record", "admit", "cancel"] {
        let home = tempfile::tempdir().unwrap();
        let mut h = Host::new(home.path()).unwrap();
        let notified = h.ui.notified.clone();
        let cancel = h.ui.cancel.clone();
        let (book, permit) = Custody::reserve(
            h.site.clone(),
            &h.proposal,
            &h.gate,
            access_after(&h.ui, change),
        )
        .unwrap();
        let w = book.recorder(h.owner().unwrap()).unwrap();
        let revise = |impact: &mut Impact| {
            if notified.is_cancelled() {
                match change {
                    "parameters" => impact.parameters = "第八项".into(),
                    "cancel" => cancel.cancel(),
                    _ => {}
                }
            }
        };
        let mut product = ProductPort {
            change: Some(&revise),
            ..Default::default()
        };
        let result = run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product).await;
        assert!(notified.is_cancelled());
        assert_eq!(product.deliveries, 0);
        assert_eq!(result.unwrap_err(), Failure::Unresolved);
        assert!(h.writer.since(4).unwrap().is_empty());
        if change == "record" {
            assert_eq!(w.facts(), Err(Error::Denied));
        } else {
            assert_eq!(w.facts().unwrap(), [Reserved]);
        }
    }
}
