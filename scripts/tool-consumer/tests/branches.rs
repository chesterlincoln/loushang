#[path = "../site.rs"]
mod site;
use loushang::harness::{
    Action::*,
    Error,
    ForkPoint::*,
    Session, SessionDirectory, SessionSummary, State,
    discovery::{Branch, Issue},
    inputs::{Change, Lane, Request},
};
use site::{Result, Site};
fn queue() -> Request {
    Request {
        id: "later".into(),
        operator: "user".into(),
        change: Change::Submit {
            lane: Lane::Steering,
            text: "先不要改".into(),
            configuration: "local".into(),
        },
    }
}

#[test]
fn before_check_copies_neither_approval_nor_queue() -> Result<()> {
    let site = Site::new()?;
    let mut parent = waiting(&site)?;
    let checkpoint = parent.inputs()?.checkpoint();
    let listing = site.list()?;
    let row = &listing.rows()[0];
    let create = || {
        row.fork(site.path(), &site, Before(3), "branch", |history, _, _| {
            history.state() == &State::Pending(3)
        })
    };
    assert_eq!(create(), Err(Issue::Session(Error::Busy)));
    drop(parent);
    create()?;
    verify_independent_histories(&site, &checkpoint)?;
    assert_eq!(create(), Err(Issue::Session(Error::Stale)));
    Ok(())
}

#[test]
fn never_skip_a_hidden_parent_or_revive_an_old_selection() -> Result<()> {
    let mut site = Site::new()?;
    nested(&site)?;
    let all = site.list()?;
    assert_eq!(all.rows().len(), 3);
    assert_eq!(all.branches(&site, |_, _, _| true)?.len(), 2);
    assert!(all.branches(&site, |_, _, _| false)?.is_empty());
    let row = &all.rows()[0];
    site.grant.generation += 1;
    assert_eq!(
        all.branches(&site, |_, _, _| true),
        Err(Issue::Session(Error::Denied))
    );
    assert_eq!(
        row.fork(site.path(), &site, Tip, "old", |_, _, _| true),
        Err(Issue::Session(Error::Denied))
    );
    site.hidden = Some("middle".into());
    let hidden = site.list()?;
    assert_eq!(hidden.rows().len(), 2);
    assert!(
        hidden
            .branches(&site, |_, _, _| panic!("不能询问隐藏关系"))?
            .is_empty()
    );
    std::fs::write(site.path().join("broken.json"), b"broken")?;
    let broken = site.list()?;
    assert_eq!(
        broken.branches(&site, |_, _, _| true),
        Err(Issue::Incomplete)
    );
    Ok(())
}

#[test]
fn no_partial_branch_when_the_log_references_a_queue() -> Result<()> {
    let site = Site::new()?;
    commit_steering(&site)?;
    let listing = site.list()?;
    assert_eq!(
        listing.rows()[0].fork(site.path(), &site, Tip, "bad", |_, _, _| true),
        Err(Issue::Session(Error::Version))
    );
    assert_eq!(site.list()?.rows().len(), 1);
    Ok(())
}

fn waiting(site: &Site) -> Result<Session> {
    let mut parent = site.start()?;
    parent.create_inputs()?;
    parent.apply(
        "start",
        Begin {
            prompt: "诊断".into(),
        },
    )?;
    let q = parent.inputs()?;
    parent.change_inputs(&q, queue())?;

    parent.apply(
        "answer",
        Assistant {
            text: String::new(),
            calls: vec!["run".into()],
        },
    )?;
    parent.apply(
        "check",
        Propose {
            call: "run".into(),
            summary: "检查".into(),
            version: "v1".into(),
            expires: 10,
        },
    )?;
    Ok(parent)
}

fn check_new_child(
    site: &Site,
    directory: &SessionDirectory,
    fresh: &SessionSummary,
) -> Result<()> {
    let child = directory.preview(fresh)?;
    assert_eq!(child.state(), &State::Idle);
    assert_eq!(child.revision(), 0);
    assert_eq!(child.ancestry()[0].entries().len(), 2);
    assert!(!site.path().join("branch.inputs").exists());
    let writer = directory.prepare_resume(fresh)?.resume()?;
    assert!(writer.since(0)?.is_empty());
    drop(writer);
    Ok(())
}

fn advance(
    directory: &SessionDirectory,
    checkpoint: &loushang::harness::inputs::Checkpoint,
) -> Result<()> {
    let mut first = directory
        .prepare_resume(&directory.summary("draft")?)?
        .resume_at_inputs(checkpoint)?;
    first.rename("title", 4, "父支继续")?;
    Ok(())
}

fn nested(site: &Site) -> Result<()> {
    site.start()?.rename("one", 0, "重复标题")?;
    let first = site.list()?;
    let row = &first.rows()[0];
    assert_eq!(
        row.fork(site.path(), site, Tip, "denied", |_, _, _| false),
        Err(Issue::Session(Error::Denied))
    );
    row.fork(site.path(), site, At(1), "middle", |_, _, _| true)?;
    let fresh = site.list()?;
    let middle = fresh.rows().iter().find(|r| r.id() == "middle").unwrap();
    middle.fork(site.path(), site, Tip, "next", |_, _, _| true)?;
    Ok(())
}

fn commit_steering(site: &Site) -> Result<()> {
    let mut s = site.start()?;
    s.create_inputs()?;
    s.apply(
        "begin",
        Begin {
            prompt: "核对".into(),
        },
    )?;
    let q = s.inputs()?;
    s.change_inputs(&q, queue())?;
    s.apply(
        "reply",
        Assistant {
            text: "已查".into(),
            calls: vec![],
        },
    )?;
    let q = s.inputs()?;
    s.commit_input(&q, &queue())?;
    Ok(())
}

fn check_origin(site: &Site, directory: &SessionDirectory, fresh: &SessionSummary) -> Result<()> {
    let list = site.list()?;
    assert_eq!(
        list.branches(site, |_, _, _| true)?,
        [Branch {
            parent: "draft",
            child: "branch",
            revision: 3,
            copied: 2
        }]
    );
    assert_eq!(directory.preview(fresh)?.revision(), 0);
    Ok(())
}

fn verify_independent_histories(
    site: &Site,
    checkpoint: &loushang::harness::inputs::Checkpoint,
) -> Result<()> {
    let directory = SessionDirectory::scan(site.path())?;
    let fresh = directory.summary("branch")?;
    check_new_child(site, &directory, &fresh)?;
    advance(&directory, checkpoint)?;
    check_origin(site, &directory, &fresh)?;
    Ok(())
}

fn fill_source(site: &Site, n: usize) -> Result<()> {
    let directory = SessionDirectory::scan(site.path())?;
    let binding = directory.summary("draft")?.binding().clone();
    for i in 0..n {
        let mut other = binding.clone();
        other.session = format!("extra{i}");
        other.workspace = "other".into();
        drop(directory.create(other)?);
    }
    Ok(())
}

fn refused_without_residue(site: &Site, result: std::result::Result<(), Issue>) -> Result<()> {
    let again = site.list()?;
    assert!(again.gaps().is_empty(), "重新发现失败 {:?}", again.gaps());
    assert_eq!(result, Err(Issue::Session(Error::Capacity)));
    for ext in ["json", "lock"] {
        assert!(!site.path().join(format!("overflow.{ext}")).exists());
    }
    assert!(
        again
            .rows()
            .iter()
            .any(|r| r.id() == "draft" && r.readable())
    );
    Ok(())
}

#[test]
fn count_includes_other_projects_on_the_same_source() -> Result<()> {
    let site = Site::new()?;
    drop(site.start()?);
    fill_source(&site, 254)?;
    let list = site.list()?;
    assert_eq!(list.rows().len(), 1);
    let row = &list.rows()[0];
    row.fork(site.path(), &site, Tip, "last", |_, _, _| true)?;
    assert_eq!(site.list()?.branches(&site, |_, _, _| true)?.len(), 1);
    refused_without_residue(
        &site,
        row.fork(site.path(), &site, Tip, "overflow", |_, _, _| true),
    )
}

#[test]
fn count_again_after_grant() -> Result<()> {
    let site = Site::new()?;
    drop(site.start()?);
    fill_source(&site, 254)?;
    let list = site.list()?;
    let row = &list.rows()[0];
    let result = row.fork(site.path(), &site, Tip, "overflow", |_, _, _| {
        // 另一项占用最后的位置。只在这里模拟受信回调期间的外部变化。
        row.fork(site.path(), &site, Tip, "last", |_, _, _| true)
            .unwrap();
        true
    });
    refused_without_residue(&site, result)
}

#[test]
fn budget_includes_hidden_log_bytes() -> Result<()> {
    let site = Site::new()?;
    drop(site.start()?);
    fill_source(&site, 1)?;
    let path = site.path().join("extra0.json");
    let parent = site.path().join("draft.json").metadata()?.len();
    // 合法 JSON 尾空白也占预算。不需要构造数万条记录。
    let mut log = std::fs::read(&path)?;
    log.resize(32 * 1024 * 1024 - parent as usize - 1, b' ');
    std::fs::write(path, log)?;
    let list = site.list()?;
    assert!(list.gaps().is_empty());
    refused_without_residue(
        &site,
        list.rows()[0].fork(site.path(), &site, Tip, "overflow", |_, _, _| true),
    )
}

#[test]
fn cancellation_before_commit_and_loss_after_commit() -> Result<()> {
    let site = Site::new()?;
    drop(site.start()?);
    let list = site.list()?;
    let row = &list.rows()[0];
    let submit = |cancel| {
        row.fork(site.path(), &site, Tip, "route", |_, _, _| {
            site.stop
                .store(cancel, std::sync::atomic::Ordering::Relaxed);
            true
        })
    };
    assert_eq!(submit(true), Err(Issue::Cancelled));
    site.stop.store(false, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(site.list()?.rows().len(), 1);
    // 已收到提交结果，但没有向客户端交付。重新核实后找回唯一目标。
    submit(false)?;
    site.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(matches!(
        loushang::harness::discovery::list(site.path(), &site.grant, &site),
        Err(Issue::Cancelled)
    ));
    site.stop.store(false, std::sync::atomic::Ordering::Relaxed);
    let fresh = site.list()?;
    assert_eq!(
        fresh.branches(&site, |_, _, _| true)?,
        [Branch {
            child: "route",
            parent: "draft",
            revision: 0,
            copied: 0
        }]
    );
    assert_eq!(submit(false), Err(Issue::Session(Error::Conflict)));
    Ok(())
}

#[test]
fn two_sources_of_work_contend_for_the_last_slot() -> Result<()> {
    let site = Site::new()?;
    drop(site.start()?);
    site.list()?.rows()[0].fork(site.path(), &site, Tip, "second", |_, _, _| true)?;
    fill_source(&site, 253)?;
    let list = site.list()?;
    assert_eq!(list.rows().len(), 2);
    let results = race(&site, list.rows());
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(matches!(
        results.into_iter().find_map(|r| r.err()),
        Some(Issue::Session(Error::Busy | Error::Capacity))
    ));
    let fresh = site.list()?;
    assert_eq!(fresh.rows().len(), 3);
    assert_eq!(fresh.branches(&site, |_, _, _| true)?.len(), 2);
    Ok(())
}

fn race(
    site: &Site,
    rows: &[loushang::harness::discovery::Row],
) -> [std::result::Result<(), Issue>; 2] {
    use std::{sync::mpsc, thread, time::Duration};
    // 两个独立请求都先通过清单复核，再同时放行，验证目录分配锁内的预算。
    thread::scope(|scope| {
        let (ready, waiting) = mpsc::channel();
        let attempts = [(0, "west"), (1, "east")].map(|(i, id)| {
            let (resume, gate) = mpsc::channel();
            let ready = ready.clone();
            scope.spawn(move || {
                rows[i].fork(site.path(), site, Tip, id, |_, _, _| {
                    ready.send(resume).unwrap();
                    gate.recv_timeout(Duration::from_secs(4)).is_ok()
                })
            })
        });
        let go = || waiting.recv_timeout(Duration::from_secs(4)).unwrap();
        for sender in [go(), go()] {
            sender.send(()).unwrap();
        }
        attempts.map(|t| t.join().unwrap())
    })
}

#[test]
fn retired_records_still_use_the_discovery_budget() -> Result<()> {
    let site = Site::new()?;
    drop(site.start()?);
    fill_source(&site, 255)?;
    let directory = SessionDirectory::scan(site.path())?;
    directory.retire(&directory.summary("extra0")?, "cleanup", None)?;
    assert!(directory.retirement("extra0")?.is_some());
    let listing = site.list()?;
    let row = &listing.rows()[0];
    refused_without_residue(
        &site,
        row.fork(site.path(), &site, Tip, "overflow", |_, _, _| true),
    )
}
