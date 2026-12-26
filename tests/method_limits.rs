use loushang::method::*;

fn criterion(i: usize) -> Check {
    Check {
        criterion: format!("rule{i}"),
        evidence: format!("proof{i}"),
    }
}

fn fixture() -> (Method, Vec<Support>) {
    let roles = vec![
        Role {
            id: "writer".into(),
            responsibility: "整理材料".into(),
            duty: Duty::Produce,
        },
        Role {
            id: "auditor".into(),
            responsibility: "核对材料".into(),
            duty: Duty::Review,
        },
    ];
    let method = Method {
        id: "report".into(),
        revision: 1,
        purpose: "整理报告".into(),
        roles,
        stages: vec![
            Stage {
                id: "a".into(),
                role: "writer".into(),
                outputs: vec!["notes".into()],
                ..Default::default()
            },
            Stage {
                id: "b".into(),
                role: "auditor".into(),
                after: vec!["a".into()],
                gates: vec![Gate {
                    artifact: "notes".into(),
                    check: criterion(0),
                }],
                ..Default::default()
            },
        ],
    };
    let support = vec![
        Support {
            role: "writer".into(),
            duty: Duty::Produce,
            capabilities: vec![],
            constraints: vec![],
            checks: vec![],
        },
        Support {
            role: "auditor".into(),
            duty: Duty::Review,
            capabilities: vec![],
            constraints: vec![],
            checks: vec![criterion(0)],
        },
    ];
    (method, support)
}

fn over(error: Error, field: Field) {
    assert_eq!((error.problem, error.field), (Problem::Limit, field));
}

#[test]
fn dense_graph_full_nested_lists() {
    let (mut method, mut support) = fixture();
    let requirements: Vec<_> = (0..128).map(|i| format!("c{i}")).collect();
    let checks: Vec<_> = (0..128).map(criterion).collect();
    for role in &mut support {
        role.capabilities = requirements.clone();
        role.constraints = requirements.clone();
        role.checks = checks.clone();
    }
    method.stages = (0..128)
        .rev()
        .map(|i| {
            let mut step = Stage {
                id: format!("s{i}"),
                after: (0..i).map(|j| format!("s{j}")).collect(),
                capabilities: requirements.clone(),
                constraints: requirements.clone(),
                ..Default::default()
            };
            if i < 64 {
                step.role = "writer".into();
                step.outputs = (0..128).map(|j| format!("product{i}-{j}")).collect();
            } else {
                step.role = "auditor".into();
                step.gates = (0..128)
                    .map(|j| Gate {
                        artifact: format!("product{}-{j}", i - 64),
                        check: criterion(j),
                    })
                    .collect();
            }
            step
        })
        .collect();
    let plan = method.compile(&support).unwrap();
    assert_eq!(
        plan.stages().map(|s| s.id.clone()).collect::<Vec<_>>(),
        (0..128).map(|i| format!("s{i}")).collect::<Vec<_>>()
    );
    assert_eq!(plan.stages().map(|s| s.gates.len()).sum::<usize>(), 8192);
    method.stages[0].gates.pop();
    let e = method.compile(&support).unwrap_err();
    assert_eq!(
        (e.problem, e.field, e.index, e.item),
        (Problem::Unchecked, Field::Output, 64, Some(127))
    );
}

#[test]
fn full_and_overflowing_lists() {
    let (mut method, mut support) = fixture();
    for i in 2..128 {
        method.roles.push(Role {
            id: format!("unused{i}"),
            responsibility: "未选用的角色".into(),
            duty: Duty::Produce,
        });
        support.push(Support {
            role: format!("extra{i}"),
            ..support[0].clone()
        });
    }
    assert!(method.compile(&support).is_ok());
    method.roles.push(method.roles[0].clone());
    over(method.compile(&support).unwrap_err(), Field::Role);
    method.roles.pop();
    support.push(support[0].clone());
    over(method.compile(&support).unwrap_err(), Field::Support);
    support.pop();
    support[127].checks = (0..129).map(criterion).collect();
    over(method.compile(&support).unwrap_err(), Field::SupportedCheck);
    support[127].checks.pop();
    method.stages[1].gates = vec![method.stages[1].gates[0].clone(); 129];
    over(method.compile(&support).unwrap_err(), Field::Gate);
    method.stages[1].gates.truncate(1);
    method.stages[0].outputs = vec!["notes".into(); 129];
    over(method.compile(&support).unwrap_err(), Field::Output);
    method.stages[0].outputs.truncate(1);
    method.stages.resize(129, Stage::default());
    over(method.compile(&support).unwrap_err(), Field::Stage);
}

#[test]
fn invalid_unicode_lines_and_names() {
    let (mut method, support) = fixture();
    for separator in ['\r', '\n', '\t', '\0', '\u{0085}', '\u{2028}', '\u{2029}'] {
        method.roles[1].responsibility = format!("one{separator}two");
        let e = method.compile(&support).unwrap_err();
        assert_eq!(
            (e.problem, e.field, e.index),
            (Problem::Invalid, Field::Responsibility, 1)
        );
    }
    method.roles[1].responsibility = "x".repeat(2048);
    method.id = "0-x_1.Y".into();
    assert!(method.compile(&support).is_ok());
    for name in ["", " id", "id ", ".id", "-a", "_b", "角色", "a/b", "a\n"] {
        method.id = name.into();
        let e = method.compile(&support).unwrap_err();
        assert_eq!((e.problem, e.field), (Problem::Invalid, Field::Method));
    }
}

#[test]
fn reject_each_fault_without_assuming_priority() {
    let (mut method, support) = fixture();
    method.stages[0].capabilities.push("extract".into());
    method.stages[1].constraints.push("only-read".into());
    for _ in 0..2 {
        let e = method.compile(&support).unwrap_err();
        assert_eq!(e.problem, Problem::Unsupported);
        match (e.field, e.index, e.item) {
            (Field::Capability, 0, Some(0)) => method.stages[0].capabilities.clear(),
            (Field::Constraint, 1, Some(0)) => method.stages[1].constraints.clear(),
            _ => panic!("unexpected location {e}"),
        }
    }
    assert!(method.compile(&support).is_ok());
}

#[test]
fn same_revision_content_is_not_interchangeable() {
    let (method, support) = fixture();
    let mut changed = method.clone();
    changed.purpose = "重新编写说明".into();
    let first = method.compile(&support).unwrap();
    let second = changed.compile(&support).unwrap();
    assert_ne!(first, second);
    assert_eq!(
        first.revise(&changed, &support).unwrap_err().problem,
        Problem::Revision
    );
    changed.revision = u64::MAX;
    let last = first.revise(&changed, &support).unwrap();
    assert_eq!(
        last.revise(&method, &support).unwrap_err().problem,
        Problem::Revision
    );
}
