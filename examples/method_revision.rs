use loushang::method::*;

fn main() -> Result<(), Error> {
    let method = Method {
        id: "feature".into(),
        revision: 1,
        purpose: "交付跨文件功能与行为测试".into(),
        roles: vec![
            Role {
                id: "dev".into(),
                responsibility: "实现并补测试".into(),
                duty: Duty::Produce,
            },
            Role {
                id: "qa".into(),
                responsibility: "在干净副本重验".into(),
                duty: Duty::Review,
            },
        ],
        stages: vec![
            Stage {
                id: "implement".into(),
                role: "dev".into(),
                capabilities: vec!["edit".into()],
                outputs: vec!["patch".into()],
                ..Default::default()
            },
            Stage {
                id: "tests".into(),
                role: "dev".into(),
                capabilities: vec!["edit".into()],
                outputs: vec!["suite".into()],
                ..Default::default()
            },
            Stage {
                id: "verify".into(),
                role: "qa".into(),
                after: vec!["implement".into(), "tests".into()],
                constraints: vec!["read-only".into()],
                gates: ["patch", "suite"]
                    .map(|name| Gate {
                        artifact: name.into(),
                        check: Check {
                            criterion: "behavior".into(),
                            evidence: "clean-run".into(),
                        },
                    })
                    .into(),
                ..Default::default()
            },
        ],
    };
    // 由产品根据自身可用能力给出，未绑定执行者或授予读写权限。
    let support = [
        Support {
            role: "dev".into(),
            duty: Duty::Produce,
            capabilities: vec!["edit".into()],
            constraints: vec![],
            checks: vec![],
        },
        Support {
            role: "qa".into(),
            duty: Duty::Review,
            capabilities: vec![],
            constraints: vec!["read-only".into()],
            checks: vec![Check {
                criterion: "behavior".into(),
                evidence: "clean-run".into(),
            }],
        },
    ];
    let original = method.compile(&support)?;
    let mut candidate = original.definition().clone();
    candidate.revision = 2;
    candidate.stages[0].after.push("tests".into());
    let proposed = original.revise(&candidate, &support)?;
    for plan in [original, proposed] {
        let ids = plan
            .stages()
            .map(|step| step.id.as_str())
            .collect::<Vec<_>>();
        println!(
            "方法 v{} 的候选顺序为 {}",
            plan.definition().revision,
            ids.join(" → ")
        );
    }
    Ok(())
}
