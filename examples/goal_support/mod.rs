//! 合成产品装配。生产环境每次应重新读可信目录并核实人员、材料与权限。
use loushang::{
    harnesswork::{Origin, Step, goal::*},
    method::*,
};

pub fn plan() -> Result<Plan, loushang::method::Error> {
    let definition = Method {
        id: "export".into(),
        revision: 3,
        purpose: "修正订单导出并独立复验".into(),
        roles: vec![
            Role {
                id: "developer".into(),
                duty: Duty::Produce,
                responsibility: "为所选要求修正导出器并添加回归检查".into(),
            },
            Role {
                id: "reviewer".into(),
                duty: Duty::Review,
                responsibility: "独立跑样本并比对每项验收条件".into(),
            },
        ],
        stages: vec![
            Stage {
                id: "verify".into(),
                role: "reviewer".into(),
                after: vec!["implement".into()],
                gates: vec![Gate {
                    artifact: "patch".into(),
                    check: Check {
                        criterion: "csv-round-trip".into(),
                        evidence: "test-report".into(),
                    },
                }],
                constraints: vec!["read-only".into()],
                ..Default::default()
            },
            Stage {
                id: "implement".into(),
                role: "developer".into(),
                outputs: vec!["patch".into()],
                ..Default::default()
            },
        ],
    };
    definition.compile(&[
        Support {
            role: "developer".into(),
            duty: Duty::Produce,
            capabilities: vec![],
            constraints: vec![],
            checks: vec![],
        },
        Support {
            role: "reviewer".into(),
            duty: Duty::Review,
            capabilities: vec![],
            constraints: vec!["read-only".into()],
            checks: vec![Check {
                criterion: "csv-round-trip".into(),
                evidence: "test-report".into(),
            }],
        },
    ])
}

pub fn project(plan: &Plan, basis: &Version) -> Result<Route, &'static str> {
    let method = plan.definition();
    let mut tasks = Vec::new();
    for stage in plan.stages() {
        let role = method
            .roles
            .iter()
            .find(|r| r.id == stage.role)
            .ok_or("方法中找不到角色")?;
        let evidence = stage
            .outputs
            .iter()
            .cloned()
            .chain(stage.gates.iter().map(|g| {
                format!(
                    "{} 通过 {}，附 {}",
                    g.artifact, g.check.criterion, g.check.evidence
                )
            }))
            .collect::<Vec<_>>()
            .join("，");
        // 多项门槛可能超过摘要上限。人仍需查看原方法中的每一项。
        let evidence = if evidence.len() <= 2048 {
            evidence
        } else {
            format!(
                "详见原方法的 {} 阶段，包含 {} 项产物、{} 项门槛",
                stage.id,
                stage.outputs.len(),
                stage.gates.len()
            )
        };
        tasks.push(Task {
            step: Step {
                id: stage.id.clone(),
                role: role.id.clone(),
            },
            action: role.responsibility.clone(),
            evidence,
        });
    }
    Ok(Route {
        basis: basis.clone(),
        method: method.id.clone(),
        method_revision: method.revision,
        source: "catalog-export-3".into(),
        context: "project-inputs-12".into(),
        limit: 2,
        tasks,
        origins: ["patch-session", "check-session"]
            .map(|session| Origin {
                store: "local".into(),
                session: session.into(),
                branch: "main".into(),
            })
            .to_vec(),
    })
}
