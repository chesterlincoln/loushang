use super::*;
use loushang::harness::{Disposition, Error as Storage, ExecutionRecovery, Session, State};
use std::path::PathBuf;
use tempfile::TempDir;

pub(super) enum Fault {
    None,
    Cancel(Cancellation),
    Revoke,
    Drift(PathBuf),
    LoseReceipt(PathBuf),
}

impl Fault {
    pub(super) fn approved(&self, roots: &WorkspaceRoots) {
        match self {
            Self::Revoke => roots.revoke(),
            Self::Drift(path) => fs::write(path, "other editor").unwrap(),
            _ => {}
        }
    }
    pub(super) fn verify(&self) -> Result<(), Failure> {
        // 排他的合成仓库，替换后第一次授权复核模拟控制权丢失。
        if let Self::LoseReceipt(path) = self
            && fs::read(path).unwrap() == b"new\n"
        {
            return Err(Failure::Policy);
        }
        Ok(())
    }
}

async fn inject(home: &TempDir, roots: &WorkspaceRoots, fault: Fault) -> (Exit, ExecutionRecovery) {
    let mut coding = select(roots, true);
    let (writer, model) = local::open(home, &coding).unwrap();
    let mut host = Host::new(roots, writer.binding(), true);
    let mut script = proposal(&coding);
    if matches!(fault, Fault::Drift(_)) {
        script.reply = |failed, text| (failed && text == "denied").then_some("未写入");
    }
    let mut turn = script.turn(&model);
    if let Fault::Cancel(token) = &fault {
        turn.options.cancellation = token.clone()
    }
    host.fault = fault;
    let (mut run, mut guard) =
        Managed::bind(writer, &mut coding, &mut host, model, &["read"]).unwrap();
    let view = select_save(&mut run).unwrap();
    let Start::Finished(report) = run
        .start(&view, "change", "替换", turn, None)
        .await
        .unwrap()
    else {
        panic!()
    };
    assert!(matches!(guard.take(), Err(Storage::Busy)));
    drop(run);
    (report.exit, guard)
}

#[tokio::test]
async fn oversized_diff_does_not_offer_a_summary_only_fallback() -> Result<(), Error> {
    let (home, roots) = local::sample()?;
    let path = home.path().join("repo/sum.rs");
    let original = "x".repeat(256 * 1024);
    fs::write(&path, &original)?;
    let (exit, mut guard) = inject(&home, &roots, Fault::None).await;
    assert_eq!(exit, Exit::Failed(Failure::Policy));
    assert!(guard.take()?.is_none());
    let (log, _) = local::open(&home, &select(&roots, true))?;
    assert!(!log.since(0)?.iter().any(|e| matches!(
        e.action,
        Action::Propose { .. } | Action::Decide { .. } | Action::Result { .. }
    )));
    assert_eq!(fs::read_to_string(path)?, original);
    Ok(())
}

#[tokio::test]
async fn cancelled_review_leaves_no_decision() -> Result<(), Error> {
    let (home, roots) = local::sample()?;
    let (exit, mut guard) = inject(&home, &roots, Fault::Cancel(Cancellation::new())).await;
    assert_eq!(exit, Exit::Failed(Failure::Cancelled));
    assert!(guard.take()?.is_none());
    let (log, _) = local::open(&home, &select(&roots, true))?;
    let entries = log.since(0)?;
    assert!(
        entries
            .iter()
            .any(|e| matches!(e.action, Action::Propose { .. }))
    );
    assert!(
        !entries
            .iter()
            .any(|e| matches!(e.action, Action::Decide { .. } | Action::Result { .. }))
    );
    assert_eq!(
        fs::read_to_string(home.path().join("repo/sum.rs"))?,
        "fn sum() -> u32 { 0 }\n"
    );
    Ok(())
}

#[tokio::test]
async fn approved_write_rechecks_the_file_before_execution() -> Result<(), Error> {
    let (home, roots) = local::sample()?;
    let path = home.path().join("repo/sum.rs");
    let (exit, mut guard) = inject(&home, &roots, Fault::Drift(path.clone())).await;
    assert_eq!(exit, Exit::Complete);
    assert!(guard.take()?.is_none());
    let coding = select(&roots, true);
    let (log, _) = local::open(&home, &coding)?;
    let entries = log.since(0)?;
    assert!(
        entries
            .iter()
            .any(|e| matches!(e.action, Action::Decide { approve: true, .. }))
    );
    assert!(
        entries.iter().any(
            |e| matches!(&e.action,Action::Result{failed:true,content,..} if content=="denied")
        )
    );
    assert_eq!(coding.work(&log).stage, Stage::Open);
    assert_eq!(fs::read_to_string(path)?, "other editor");
    Ok(())
}

#[tokio::test]
async fn revoked_after_decision_is_not_started() -> Result<(), Error> {
    let (home, roots) = local::sample()?;
    let stamp = roots.registration_stamp()?;
    let (exit, guard) = inject(&home, &roots, Fault::Revoke).await;
    assert_eq!(exit, Exit::Failed(Failure::Unresolved));
    assert!(roots.verify().is_err());
    roots.try_release().map_err(|(e, _)| e)?;
    let roots = WorkspaceRoots::reopen(
        home.path().join("repo"),
        home.path().join("state"),
        &[],
        &stamp,
    )?;
    assert_eq!(
        fs::read_to_string(home.path().join("repo/sum.rs"))?,
        "fn sum() -> u32 { 0 }\n"
    );
    // 原执行者在批准通知内同步撤根，执行前就被挡住。
    settle(&home, &roots, guard, Disposition::NotStarted)
}

#[tokio::test]
async fn losing_the_result_after_replacement_never_repeats_the_write() -> Result<(), Error> {
    use std::os::unix::fs::MetadataExt;
    let (home, roots) = local::sample()?;
    let repo = home.path().join("repo");
    let path = repo.join("sum.rs");
    let (exit, guard) = inject(&home, &roots, Fault::LoseReceipt(path.clone())).await;
    assert_eq!(exit, Exit::Failed(Failure::Unresolved));
    // 仅本次排他试验能确定写者和任务。同步执行已退出，核实替换内容、持久化及无残留。
    let installed = fs::File::open(&path)?;
    installed.sync_all()?;
    fs::File::open(&repo)?.sync_all()?;
    assert_eq!(fs::read_dir(&repo)?.count(), 1);
    assert_eq!(fs::read_to_string(&path)?, "new\n");
    settle(&home, &roots, guard, Disposition::Succeeded)?;
    assert_eq!(installed.metadata()?.ino(), fs::metadata(&path)?.ino());
    assert_eq!(fs::read_to_string(path)?, "new\n");
    Ok(())
}

fn settle(
    home: &TempDir,
    roots: &WorkspaceRoots,
    mut guard: ExecutionRecovery,
    outcome: Disposition,
) -> Result<(), Error> {
    let coding = select(roots, true);
    let (mut log, _) = local::open(home, &coding)?;
    let duty = guard.take()?.ok_or("丢失执行责任")?;
    assert!(guard.take()?.is_none());
    assert_eq!(log.state(), &State::Unresolved(duty.call().to_owned()));
    assert!(matches!(log.execution_recovery(), Err(Storage::State)));
    assert!(matches!(
        log.since(duty.decision() - 1)?[0].action,
        Action::Decide { approve: true, .. }
    ));
    let proof = duty.confirm(outcome);
    assert!(log.reconcile("resolve", &proof)?.fresh);
    drop(log);
    let (mut log, _) = local::open(home, &coding)?;
    assert!(!log.reconcile("resolve", &proof)?.fresh);
    check_settlement(&log, outcome);
    assert!(coding.work(&log).changes.is_empty());
    Ok(())
}

fn check_settlement(log: &Session, outcome: Disposition) {
    assert_eq!(log.state(), &State::Idle);
    let entries = log.since(0).unwrap();
    assert_eq!(
        entries
            .iter()
            .filter(|e| matches!(e.action, Action::Decide { .. }))
            .count(),
        1
    );
    assert_eq!(
        entries
            .iter()
            .filter(|e| matches!(e.action,Action::Settled{outcome:d,..} if d==outcome))
            .count(),
        1
    );
    assert!(
        !entries
            .iter()
            .any(|e| matches!(e.action, Action::Result { .. }))
    );
}
