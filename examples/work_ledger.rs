use loushang::{harnesswork::*, method};
use std::collections::BTreeMap;

fn plan() -> Result<method::Plan, method::Error> {
    use method::*;
    let candidate = Method {
        id: "inspect".into(),
        revision: 2,
        purpose: "交付带出处的变更分析".into(),
        roles: vec![
            Role {
                id: "author".into(),
                responsibility: "收集变更影响".into(),
                duty: Duty::Produce,
            },
            Role {
                id: "reader".into(),
                responsibility: "复核出处".into(),
                duty: Duty::Review,
            },
        ],
        stages: vec![
            Stage {
                id: "audit".into(),
                role: "reader".into(),
                after: vec!["report".into()],
                gates: vec![Gate {
                    artifact: "notes".into(),
                    check: Check {
                        criterion: "traceable".into(),
                        evidence: "citations".into(),
                    },
                }],
                ..Default::default()
            },
            Stage {
                id: "report".into(),
                role: "author".into(),
                outputs: vec!["notes".into()],
                ..Default::default()
            },
        ],
    };
    // 受信产品给出支持项。实际只读权限和人员隔离由装配方另查。
    candidate.compile(&[
        Support {
            role: "author".into(),
            duty: Duty::Produce,
            capabilities: vec![],
            constraints: vec![],
            checks: vec![],
        },
        Support {
            role: "reader".into(),
            duty: Duty::Review,
            capabilities: vec![],
            constraints: vec![],
            checks: vec![Check {
                criterion: "traceable".into(),
                evidence: "citations".into(),
            }],
        },
    ])
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 产品保留完整计划和此次请求，工作记录只保存稳定引用与必要投影。
    let snapshots = BTreeMap::from([("snapshot-44", (plan()?, "查阅同步变更的影响"))]);
    let (plan, _) = &snapshots["snapshot-44"];
    let scope = Scope {
        product: "analysis".into(),
        workspace: "project-a".into(),
    };
    let work = WorkId {
        scope: scope.clone(),
        id: "work-42".into(),
    };
    let mut ledger = Ledger::new(scope)?;
    let origins = ["writing", "review"].map(|session| Origin {
        store: "local-1".into(),
        session: session.into(),
        branch: "main".into(),
    });
    let mut head = ledger.accept(Admission {
        operation: "prepare-44".into(),
        work: work.clone(),
        target: "changes".into(),
        revision: 4,
        batch: "batch-8".into(),
        binding: "snapshot-44".into(),
        method: plan.definition().id.clone(),
        method_revision: plan.definition().revision,
        steps: plan
            .stages()
            .map(|s| Step {
                id: s.id.clone(),
                role: s.role.clone(),
            })
            .collect(),
        origins: origins.to_vec(),
    })?;
    // 两个不同会话各自确认的来源。这里用合成标识替代实际 Transcript 交接。
    for (step, origin) in plan.stages().zip(origins) {
        let op = format!("source-{}", step.id);
        let source = Source {
            work: work.clone(),
            origin,
            position: 1,
            version: format!("record-{}", step.id),
        };
        head = ledger.link(
            &head,
            Link {
                operation: op,
                step: step.id.clone(),
                source,
            },
        )?;
    }
    let saved = ledger.history(&work)?.to_vec();
    drop(ledger);
    let view = View::replay(&head, &saved)?;
    let a = view.admission();
    let (_, purpose) = snapshots.get(a.binding.as_str()).ok_or("原计划不可用")?;
    println!(
        "{}，工作 {}，批次 {}，方法 {} v{}，截至序号 {}",
        purpose,
        a.work.id,
        a.batch,
        a.method,
        a.method_revision,
        view.head().sequence()
    );
    for step in &a.steps {
        if let Some(link) = view.latest(&step.id) {
            let source = &link.source;
            println!(
                "{} 的 {} 来自库 {}、会话 {}、分支 {}、提交 {}、版本 {}",
                step.role,
                step.id,
                source.origin.store,
                source.origin.session,
                source.origin.branch,
                source.position,
                source.version
            );
        }
    }
    println!("以上只确认来源已登记，尚未核验交付。");
    Ok(())
}
