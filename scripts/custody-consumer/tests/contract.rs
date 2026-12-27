use custody::{
    Actor::{Deputy, Editor},
    Control, Executor, Point,
    Scope::{Execute as Archive, RefuseOnly, Review},
};
use loushang::{
    agent::Failure::{Cancelled, Duplicate, Policy, Unresolved},
    harness::Disposition::{NotStarted, Succeeded},
    hosting::{Error, WorkspaceRoots},
};
use loushang::{
    ai::Cancellation,
    harness::governance::approval::{Answer, Review as Question},
};
use std::{
    fs::{self, DirBuilder},
    os::unix::fs::DirBuilderExt,
};
use tempfile::TempDir;

fn approve(item: Question<'_>) -> Option<Answer> {
    Some(match item.details() {
        None => item.open(),
        Some(details) => details.approve(),
    })
}

fn decline(item: Question<'_>) -> Option<Answer> {
    Some(if item.details().is_some() {
        item.refuse()
    } else {
        item.open()
    })
}

fn new_site() -> (TempDir, Control, Executor) {
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("project");
    let state = temp.path().join("state");
    for path in [&project, &state] {
        DirBuilder::new().mode(0o700).create(path).unwrap();
    }
    let roots = WorkspaceRoots::open(&project, &state, &[]).unwrap();
    let stamp = roots.registration_stamp().unwrap();
    assert!(roots.try_release().is_ok());
    let (control, executor) = Control::open(&project, &state, &stamp).unwrap();
    (temp, control, executor)
}

#[tokio::test]
async fn only_the_right_actor_site_and_generation_can_start() {
    let (_a, mut office, mut job) = new_site();
    let (_b, mut other, mut second) = new_site();
    let old = office.grant(Editor, Archive).unwrap();
    assert!(office.grant(Deputy, Archive).is_err());
    let foreign = other.grant(Editor, Archive).unwrap();
    assert_eq!(office.query(Deputy, &old), Err(Policy));
    assert_eq!(
        job.archive(1, Deputy, &old, &Cancellation::new(), approve, |_| {})
            .await,
        Err(Policy)
    );
    assert_eq!(
        job.archive(1, Editor, &foreign, &Cancellation::new(), approve, |_| {})
            .await,
        Err(Policy)
    );
    assert_eq!(
        second
            .archive(1, Editor, &old, &Cancellation::new(), approve, |_| {})
            .await,
        Err(Policy)
    );
    let next = office.takeover(&old, Editor, Archive).unwrap();
    assert!(office.takeover(&old, Deputy, Archive).is_err());
    assert!(!office.revoke(&old).unwrap());
    assert_eq!(
        job.archive(1, Editor, &old, &Cancellation::new(), approve, |_| {})
            .await,
        Err(Policy)
    );
    assert_eq!(
        job.archive(1, Editor, &next, &Cancellation::new(), approve, |_| {})
            .await,
        Ok(true)
    );
    assert_eq!(
        job.archive(1, Editor, &next, &Cancellation::new(), approve, |_| {})
            .await,
        Err(Duplicate)
    );
    assert_eq!((job.archived(), second.archived()), (1, 0));
}

async fn takeover(point: Point) -> (TempDir, Control, Executor, custody::Ticket, custody::Ticket) {
    let (dir, mut office, mut job) = new_site();
    let old = office.grant(Editor, Archive).unwrap();
    let mut successor = None;
    let result = job
        .archive(1, Editor, &old, &Cancellation::new(), approve, |phase| {
            if phase == point {
                successor = Some(office.takeover(&old, Deputy, Archive).unwrap());
            }
        })
        .await;
    assert_eq!(result, Err(Unresolved));
    (dir, office, job, old, successor.unwrap())
}

#[tokio::test]
async fn takeover_between_positive_decision_and_dispatch_preserves_non_start() {
    let (_dir, mut office, mut job, old, next) = takeover(Point::BeforeStart).await;
    assert_eq!(job.archived(), 0);
    assert!(!job.needs_cleanup());
    assert_eq!(office.query(Editor, &old), Err(Policy));
    assert_eq!(
        job.archive(2, Deputy, &next, &Cancellation::new(), approve, |_| {})
            .await,
        Err(Unresolved)
    );
    assert_eq!(job.maintain(), Ok(Some(NotStarted)));
    assert_eq!(job.maintain(), Ok(None));
    assert_eq!(
        job.archive(1, Deputy, &next, &Cancellation::new(), approve, |_| {})
            .await,
        Err(Duplicate)
    );
    assert_eq!(
        job.archive(2, Deputy, &next, &Cancellation::new(), approve, |_| {})
            .await,
        Ok(true)
    );
    assert_eq!(job.archived(), 1);
    // 同目标已有成功副本，本次新调用没启动，不能沿用上一份结果。
    let third = job
        .archive(3, Deputy, &next, &Cancellation::new(), approve, |phase| {
            if phase == Point::BeforeStart {
                office.revoke(&next).unwrap();
            }
        })
        .await;
    assert_eq!(third, Err(Unresolved));
    assert_eq!(job.maintain(), Ok(Some(NotStarted)));
    assert_eq!(job.archived(), 1);
}

#[tokio::test]
async fn revoke_during_execution_keeps_original_cleanup_and_blocks_release() {
    let (_dir, mut office, mut job) = new_site();
    let old = office.grant(Editor, Archive).unwrap();
    let r = job
        .archive(1, Editor, &old, &Cancellation::new(), approve, |point| {
            if point == Point::Started {
                assert!(!office.idle());
                assert!(office.revoke(&old).unwrap());
                assert!(!office.revoke(&old).unwrap());
            }
        })
        .await;
    assert_eq!(r, Err(Unresolved));
    assert!(job.needs_cleanup());
    assert_eq!(job.archived(), 1);
    let next = office.grant(Deputy, Archive).unwrap();
    assert_eq!(
        job.archive(2, Editor, &old, &Cancellation::new(), approve, |_| {})
            .await,
        Err(Policy)
    );
    assert_eq!(
        job.archive(2, Deputy, &next, &Cancellation::new(), approve, |_| {})
            .await,
        Err(Unresolved)
    );
    let Err((Error::Busy, mut office)) = office.release() else {
        panic!("提前释放")
    };
    assert!(office.grant(Deputy, Archive).is_err());
    assert_eq!(job.maintain(), Ok(Some(Succeeded)));
    assert_eq!(job.maintain(), Ok(None));
    assert_eq!(job.archived(), 1);
    assert!(!job.needs_cleanup());
    assert!(office.idle());
    drop(job);
    assert!(office.release().is_ok());
}

#[tokio::test]
async fn withdrawing_read_still_allows_refusal_after_detail_delivery() {
    let (_dir, mut office, mut job) = new_site();
    let ticket = office.grant(Editor, Archive).unwrap();
    let r = job
        .archive(1, Editor, &ticket, &Cancellation::new(), decline, |p| {
            if p == Point::Details {
                office.withdraw_read(&ticket).unwrap();
            }
        })
        .await;
    assert_eq!(office.query(Editor, &ticket), Ok(RefuseOnly));
    assert_eq!(r, Ok(false));
    assert_eq!(job.archived(), 0);
    assert!(office.idle());
}

async fn narrow_after_approval(point: Point) -> (TempDir, Control, Executor) {
    let (dir, mut office, mut job) = new_site();
    let ticket = office.grant(Editor, Archive).unwrap();
    let result = job
        .archive(1, Editor, &ticket, &Cancellation::new(), approve, |phase| {
            if phase == point {
                office.withdraw_read(&ticket).unwrap();
            }
        })
        .await;
    assert_eq!(result, Err(Unresolved));
    assert_eq!(office.query(Editor, &ticket), Ok(RefuseOnly));
    (dir, office, job)
}

#[tokio::test]
async fn shrinking_execution_scope_after_approval_blocks_start() {
    let (_dir, _office, mut job) = narrow_after_approval(Point::BeforeStart).await;
    assert_eq!(job.archived(), 0);
    assert_eq!(job.maintain(), Ok(Some(NotStarted)));
}

#[tokio::test]
async fn a_partial_revoke_after_dispatch_also_keeps_cleanup() {
    let (_dir, office, mut job) = narrow_after_approval(Point::Started).await;
    assert!(job.needs_cleanup());
    assert_eq!(job.latest_target(), Some("收件箱/42"));
    assert_eq!(job.maintain(), Ok(Some(Succeeded)));
    assert!(!job.needs_cleanup());
    assert!(office.idle());
    assert_eq!(job.archived(), 1);
}

#[tokio::test]
async fn review_is_not_approval_and_earlier_questions_do_not_transfer() {
    let (_dir, mut office, mut job) = new_site();
    let reader = office.grant(Editor, Review).unwrap();
    assert_eq!(
        job.archive(1, Editor, &reader, &Cancellation::new(), approve, |_| {})
            .await,
        Err(Policy)
    );
    assert_eq!(job.maintain(), Ok(None));
    let active = office.takeover(&reader, Editor, Archive).unwrap();
    let r = job
        .archive(2, Editor, &active, &Cancellation::new(), approve, |p| {
            if p == Point::Details {
                office.takeover(&active, Deputy, Archive).unwrap();
            }
        })
        .await;
    assert_eq!(r, Err(Policy));
    assert_eq!(job.maintain(), Ok(None));
    assert_eq!(job.archived(), 0);
}

#[tokio::test]
async fn replacing_the_registered_project_fences_the_ticket() {
    let (dir, mut office, mut job) = new_site();
    let ticket = office.grant(Editor, Archive).unwrap();
    let project = dir.path().join("project");
    let previous = dir.path().join("previous");
    let r = job
        .archive(1, Editor, &ticket, &Cancellation::new(), approve, |p| {
            if p == Point::BeforeStart {
                fs::rename(&project, &previous).unwrap();
                fs::create_dir(&project).unwrap();
            }
        })
        .await;
    assert_eq!(r, Err(Unresolved));
    assert_eq!(job.archived(), 0);
    assert_eq!(office.query(Editor, &ticket), Err(Policy));
    fs::remove_dir(&project).unwrap();
    fs::rename(previous, project).unwrap();
    assert_eq!(office.query(Editor, &ticket), Err(Policy));
    assert!(job.maintain().is_err());
    assert!(!office.idle());
}

#[tokio::test]
async fn return_to_the_same_actor_cannot_replay_a_previous_decision() {
    let (_dir, mut office, mut job, old, next) = takeover(Point::Started).await;
    let back = office.takeover(&next, Editor, Archive).unwrap();
    assert_eq!(office.query(Editor, &old), Err(Policy));
    assert_eq!(office.query(Deputy, &next), Err(Policy));
    assert_eq!(
        job.archive(2, Editor, &back, &Cancellation::new(), approve, |_| {})
            .await,
        Err(Unresolved)
    );
    assert_eq!(job.maintain(), Ok(Some(Succeeded)));
    assert_eq!(
        job.archive(1, Editor, &back, &Cancellation::new(), approve, |_| {})
            .await,
        Err(Duplicate)
    );
    assert_eq!(
        job.archive(2, Editor, &back, &Cancellation::new(), decline, |_| {})
            .await,
        Ok(false)
    );
    assert_eq!(job.archived(), 1);
}

#[tokio::test]
async fn losing_the_issuer_stops_delivery_but_preserves_the_original_duty() {
    let (_dir, mut office, mut job) = new_site();
    let ticket = office.grant(Editor, Archive).unwrap();
    let mut owner = Some(office);
    let r = job
        .archive(1, Editor, &ticket, &Cancellation::new(), approve, |p| {
            if p == Point::BeforeStart {
                owner.take();
            }
        })
        .await;
    assert_eq!(r, Err(Unresolved));
    assert_eq!(job.maintain(), Ok(Some(NotStarted)));
    assert_eq!(
        job.archive(2, Editor, &ticket, &Cancellation::new(), approve, |_| {})
            .await,
        Err(Policy)
    );
    assert_eq!(job.archived(), 0);
}
#[tokio::test]
async fn a_summary_recipient_can_deny_without_opening_private_details() {
    let (_dir, mut office, mut job) = new_site();
    let limited = office.grant(Editor, RefuseOnly).unwrap();
    assert_eq!(
        job.archive(
            1,
            Editor,
            &limited,
            &Cancellation::new(),
            |item| {
                assert!(item.details().is_none());
                Some(item.refuse())
            },
            |_| panic!("不得展开或执行")
        )
        .await,
        Ok(false)
    );
    assert_eq!(job.archived(), 0);
}
#[tokio::test]
async fn the_full_box_cannot_admit_another_delivery() {
    let (_dir, mut office, mut job) = new_site();
    let ticket = office.grant(Editor, Archive).unwrap();
    for seq in 1..=2 {
        assert_eq!(
            job.archive(seq, Editor, &ticket, &Cancellation::new(), approve, |_| {})
                .await,
            Ok(true)
        );
    }
    assert_eq!(
        job.archive(
            3,
            Editor,
            &ticket,
            &Cancellation::new(),
            |_| panic!("容量已满"),
            |_| panic!("容量已满")
        )
        .await,
        Err(Policy)
    );
    assert_eq!(job.archived(), 2);
}

#[tokio::test]
async fn cancellation_before_admission_spends_no_number() {
    let (_dir, mut office, mut job) = new_site();
    let ticket = office.grant(Editor, Archive).unwrap();
    let cancel = Cancellation::new();
    cancel.cancel();
    assert_eq!(
        job.archive(1, Editor, &ticket, &cancel, approve, |_| panic!("不应询问"))
            .await,
        Err(Cancelled)
    );
    assert!(office.idle());
    assert_eq!(
        job.archive(1, Editor, &ticket, &Cancellation::new(), approve, |_| {})
            .await,
        Ok(true)
    );
}

#[tokio::test]
async fn cancellation_of_an_approved_call_keeps_the_actual_disposition() {
    let (_dir, mut office, mut job) = new_site();
    let ticket = office.grant(Editor, Archive).unwrap();
    for (seq, point, outcome) in [
        (1, Point::BeforeStart, NotStarted),
        (2, Point::Started, Succeeded),
    ] {
        let cancel = Cancellation::new();
        let result = job
            .archive(seq, Editor, &ticket, &cancel, approve, |phase| {
                if phase == point {
                    cancel.cancel();
                }
            })
            .await;
        assert_eq!(result, Err(Unresolved));
        assert_eq!(job.needs_cleanup(), point == Point::Started);
        assert!(!office.idle());
        assert_eq!(job.maintain(), Ok(Some(outcome)));
        assert_eq!(job.archived(), usize::from(point == Point::Started));
        assert!(!job.needs_cleanup());
        assert!(office.idle());
    }
}

#[test]
fn a_failed_dispatch_cannot_be_retried_in_place() {
    use loushang::harness::governance::control::bind;
    let (mut issuer, mut gate) = bind(|| true);
    let ticket = issuer.grant(7, Archive).unwrap();
    let cancel = Cancellation::new();
    assert_eq!(gate.dispatch(&cancel, || panic!("未准入")), Err(Policy));
    assert_eq!(gate.begin(7, &ticket, 2, &cancel), Err(Duplicate));
    gate.begin(7, &ticket, 1, &cancel).unwrap();
    assert_eq!(gate.dispatch(&cancel, || Err(Unresolved)), Err(Unresolved));
    assert_eq!(
        gate.dispatch(&cancel, || panic!("不可重发")),
        Err(Duplicate)
    );
    issuer.close();
    assert!(gate.pending().unwrap());
    gate.finish().unwrap();
    assert!(issuer.idle());
}

#[tokio::test]
async fn cancellation_while_reviewing_lapses_the_answer() {
    let (_dir, mut office, mut job) = new_site();
    let ticket = office.grant(Editor, Archive).unwrap();
    let cancel = Cancellation::new();
    let result = job
        .archive(1, Editor, &ticket, &cancel, approve, |phase| {
            assert!(phase == Point::Details);
            cancel.cancel();
        })
        .await;
    assert_eq!(result, Err(Cancelled));
    assert_eq!(job.maintain(), Ok(None));
    assert!(office.idle());
    assert_eq!(job.archived(), 0);
    assert_eq!(
        job.archive(1, Editor, &ticket, &Cancellation::new(), approve, |_| {})
            .await,
        Err(Duplicate)
    );
}
