use loushang::method::*;

fn main() -> Result<(), Error> {
    // 例中用产品提供的词汇描述只读分析和独立核查。
    let check = Check {
        criterion: "traceable".into(),
        evidence: "source-list".into(),
    };
    let method = Method {
        id: "review-notes".into(),
        revision: 1,
        purpose: "整理带出处的影响分析".into(),
        roles: vec![
            Role {
                id: "analyst".into(),
                responsibility: "汇总影响".into(),
                duty: Duty::Produce,
            },
            Role {
                id: "reader".into(),
                responsibility: "核对出处".into(),
                duty: Duty::Review,
            },
        ],
        stages: vec![
            Stage {
                id: "summarize".into(),
                role: "analyst".into(),
                outputs: vec!["notes".into()],
                constraints: vec!["read-only".into()],
                ..Default::default()
            },
            Stage {
                id: "audit".into(),
                role: "reader".into(),
                after: vec!["summarize".into()],
                constraints: vec!["read-only".into()],
                gates: vec![Gate {
                    artifact: "notes".into(),
                    check,
                }],
                ..Default::default()
            },
        ],
    };
    // 合成产品独立提供支持项，不能直接信任方法里的要求。
    let mut support =
        [("analyst", Duty::Produce), ("reader", Duty::Review)].map(|(role, duty)| Support {
            role: role.into(),
            duty,
            capabilities: vec![],
            constraints: vec!["read-only".into()],
            checks: vec![],
        });
    let plan = match method.compile(&support) {
        Err(e) if e.problem == Problem::Unsupported && e.field == Field::Gate => {
            // index 和 item 都按原始声明从 0 计数。
            let stage = &method.stages[e.index];
            if let Some(item) = e.item {
                let gate = &stage.gates[item];
                println!(
                    "声明阶段 {}（{}）的门槛 {} 缺少对 {} 的检查支持",
                    e.index, stage.id, item, gate.artifact
                );
            }
            // 模拟重新查询后，产品已能核对来源清单。
            support[1].checks.push(Check {
                criterion: "traceable".into(),
                evidence: "source-list".into(),
            });
            method.compile(&support)?
        }
        Err(e) => return Err(e),
        Ok(plan) => plan,
    };
    println!(
        "候选方法 {} v{}",
        plan.definition().id,
        plan.definition().revision
    );
    for stage in plan.stages() {
        println!(
            "{} 负责 {}，约束 {:?}",
            stage.role, stage.id, stage.constraints
        );
        for gate in &stage.gates {
            println!(
                "核对 {} 的 {}，需 {}",
                gate.artifact, gate.check.criterion, gate.check.evidence
            );
        }
    }
    Ok(())
}
