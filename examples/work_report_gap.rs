//! 单次合成执行成功，报告无法确认。保留原效果和旧位置，冷读只作核对。
#[cfg(target_os = "linux")]
#[path = "work_custody_support/dispatch.rs"]
mod dispatch;
#[cfg(target_os = "linux")]
mod work_custody_support;

#[cfg(target_os = "linux")]
fn main() -> work_custody_support::Result<()> {
    use dispatch::*;
    use loushang::harnesswork::{
        attempts::*,
        custody::{Error as Failure, Journal, Key, Status, load},
        *,
    };
    use std::{fs::Permissions, os::unix::fs::PermissionsExt};
    use work_custody_support::{inventory, locations};
    let (_root, data, index) = locations()?;
    let plan = inventory();
    let mut book = Ledger::new(plan.work.scope.clone())?;
    let key = Key {
        ledger: book.archive_id(),
        work: plan.work.clone(),
    };
    let mut j = Journal::reserve(&mut book, &key, &data, &index)?;
    let source = Evidence::new(Sample::default());
    let (count, sent, _) = dispatch(&mut book, &mut j, &source)?;
    // 预先批准的合成任务，只在首次登记且持久确认之后交给这一个执行者。
    let calls = std::cell::Cell::new(0);
    let execute = || {
        calls.set(calls.get() + 1);
        Artifact {
            id: "inventory-sheet".into(),
            version: "v1".into(),
        }
    };
    let item = execute();
    let origin = Source {
        work: key.work.clone(),
        origin: plan.origins[0].clone(),
        position: 1,
        version: "v1".into(),
    };
    let proof = Proof {
        source: origin.clone(),
        attempt: count.clone(),
        actor: "checker".into(),
        effect: "shelf-count".into(),
        subject: None,
        finding: Finding::Produced(item),
    };
    source
        .reader()
        .results
        .set(proof)
        .map_err(|_| "效果键已有原证")?;
    let link = book.link(
        &sent,
        Link {
            operation: "source".into(),
            step: "count".into(),
            source: origin.clone(),
        },
    )?;
    let previous = persist(&mut j, &book, &link)?;
    let report = book.report(
        &link,
        Report {
            operation: "reported".into(),
            attempt: count,
            link: link.clone(),
        },
        &source,
    )?;
    // 仅在私有临时父目录中模拟权限异常。不得对真实保管位置做此实验。
    index.set_permissions(Permissions::from_mode(0o710))?;
    match j.append(&book, &report) {
        Err(Failure::Unconfirmed) => {
            let Status::Uncertain(Some(floor)) = j.status() else {
                return Err("无法确认原位置".into());
            };
            assert_eq!(floor, previous);
            // 真实产品在原关联中保留效果键、最后确认及原证。停止新交接并核查原执行者。
            assert_eq!(
                source
                    .reader()
                    .read(&origin)
                    .map_err(|_| "原证缺失")?
                    .effect,
                "shelf-count"
            );
            drop(j);
            // 模拟有权管理员已核实原绑定，恢复夹具的私有权限。全程不修写历史。
            index.set_permissions(Permissions::from_mode(0o700))?;
            let cold = load(&key, Some(&floor), &data, &index)?;
            assert_eq!(cold.mark(), &floor);
            assert!(cold.find("reported").is_none());
            assert!(matches!(cold.view()?.progress(), Progress::Pending(_)));
            println!("执行方已产出清单，工作报告仍待核实。保留原证与效果键，不重复盘点。");
        }
        other => {
            other?;
            return Err("未触发预设故障".into());
        }
    }
    assert_eq!(calls.get(), 1);
    Ok(())
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn only_one_execution_when_reporting_loses_confirmation() {
    main().unwrap()
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("本示例仅支持 Linux 本机保管。");
}
