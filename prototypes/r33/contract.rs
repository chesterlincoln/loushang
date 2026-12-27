use custody::{
    Actor::{Deputy, Editor},
    Control, Executor, Point,
    Scope::{Archive, RefuseOnly, Review},
};
use loushang::{
    agent::Failure::{Duplicate, Policy, Unresolved},
    harness::Disposition::{NotStarted, Succeeded},
    hosting::{Error, WorkspaceRoots},
};
use std::{
    fs::{self, DirBuilder},
    os::unix::fs::DirBuilderExt,
};
use tempfile::TempDir;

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
        job.archive(1, Deputy, &old, true, |_| {}).await,
        Err(Policy)
    );
    assert_eq!(
        job.archive(1, Editor, &foreign, true, |_| {}).await,
        Err(Policy)
    );
    assert_eq!(
        second.archive(1, Editor, &old, true, |_| {}).await,
        Err(Policy)
    );
    let next = office.takeover(&old, Editor, Archive).unwrap();
    assert!(office.takeover(&old, Deputy, Archive).is_err());
    assert!(!office.revoke(&old).unwrap());
    assert_eq!(
        job.archive(1, Editor, &old, true, |_| {}).await,
        Err(Policy)
    );
    assert_eq!(job.archive(1, Editor, &next, true, |_| {}).await, Ok(true));
    assert_eq!(
        job.archive(1, Editor, &next, true, |_| {}).await,
        Err(Duplicate)
    );
    assert_eq!((job.archived(), second.archived()), (1, 0));
}

async fn takeover(point: Point) -> (TempDir, Control, Executor, custody::Ticket, custody::Ticket) {
    let (dir, mut office, mut job) = new_site();
    let old = office.grant(Editor, Archive).unwrap();
    let mut successor = None;
    let result = job
        .archive(1, Editor, &old, true, |phase| {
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
        job.archive(2, Deputy, &next, true, |_| {}).await,
        Err(Unresolved)
    );
    assert_eq!(job.maintain(), Ok(Some(NotStarted)));
    assert_eq!(job.maintain(), Ok(None));
    assert_eq!(
        job.archive(1, Deputy, &next, true, |_| {}).await,
        Err(Duplicate)
    );
    assert_eq!(job.archive(2, Deputy, &next, true, |_| {}).await, Ok(true));
    assert_eq!(job.archived(), 1);
    // 同目标已有成功副本，本次新调用没启动，不能沿用上一份结果。
    let third = job
        .archive(3, Deputy, &next, true, |phase| {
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
        .archive(1, Editor, &old, true, |point| {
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
        job.archive(2, Editor, &old, true, |_| {}).await,
        Err(Policy)
    );
    assert_eq!(
        job.archive(2, Deputy, &next, true, |_| {}).await,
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
        .archive(1, Editor, &ticket, false, |p| {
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
        .archive(1, Editor, &ticket, true, |phase| {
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
        job.archive(1, Editor, &reader, true, |_| {}).await,
        Err(Policy)
    );
    assert_eq!(job.maintain(), Ok(None));
    let active = office.takeover(&reader, Editor, Archive).unwrap();
    let r = job
        .archive(2, Editor, &active, true, |p| {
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
        .archive(1, Editor, &ticket, true, |p| {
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
        job.archive(2, Editor, &back, true, |_| {}).await,
        Err(Unresolved)
    );
    assert_eq!(job.maintain(), Ok(Some(Succeeded)));
    assert_eq!(
        job.archive(1, Editor, &back, true, |_| {}).await,
        Err(Duplicate)
    );
    assert_eq!(
        job.archive(2, Editor, &back, false, |_| {}).await,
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
        .archive(1, Editor, &ticket, true, |p| {
            if p == Point::BeforeStart {
                owner.take();
            }
        })
        .await;
    assert_eq!(r, Err(Unresolved));
    assert_eq!(job.maintain(), Ok(Some(NotStarted)));
    assert_eq!(
        job.archive(2, Editor, &ticket, true, |_| {}).await,
        Err(Policy)
    );
    assert_eq!(job.archived(), 0);
}
#[tokio::test]
async fn a_summary_recipient_can_deny_without_opening_private_details() {
    let (_dir, mut office, mut job) = new_site();
    let limited = office.grant(Editor, RefuseOnly).unwrap();
    assert_eq!(
        job.archive(1, Editor, &limited, false, |_| panic!("不得展开或执行"))
            .await,
        Ok(false)
    );
    assert_eq!(job.archived(), 0);
}
