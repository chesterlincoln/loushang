use loushang::method::*;

fn fixture() -> (Method, Vec<Support>) {
    let check = Check {
        criterion: "behavior".into(),
        evidence: "report".into(),
    };
    let method = Method {
        id: "feature".into(),
        revision: 1,
        purpose: "交付功能并复核".into(),
        roles: vec![
            Role {
                id: "builder".into(),
                responsibility: "实现和测试".into(),
                duty: Duty::Produce,
            },
            Role {
                id: "qa".into(),
                responsibility: "复核行为".into(),
                duty: Duty::Review,
            },
        ],
        stages: vec![
            Stage {
                id: "review".into(),
                role: "qa".into(),
                after: vec!["write".into(), "test".into()],
                gates: ["patch", "suite"]
                    .map(|artifact| Gate {
                        artifact: artifact.into(),
                        check: check.clone(),
                    })
                    .into(),
                constraints: vec!["read-only".into()],
                ..Default::default()
            },
            Stage {
                id: "write".into(),
                role: "builder".into(),
                outputs: vec!["patch".into()],
                capabilities: vec!["edit".into()],
                ..Default::default()
            },
            Stage {
                id: "test".into(),
                role: "builder".into(),
                outputs: vec!["suite".into()],
                ..Default::default()
            },
        ],
    };
    let support = vec![
        Support {
            role: "builder".into(),
            duty: Duty::Produce,
            capabilities: vec!["edit".into()],
            constraints: vec![],
            checks: vec![],
        },
        Support {
            role: "qa".into(),
            duty: Duty::Review,
            capabilities: vec!["inspect".into()],
            constraints: vec!["read-only".into()],
            checks: vec![check],
        },
    ];
    (method, support)
}
fn order(plan: &Plan) -> Vec<&str> {
    plan.stages().map(|s| s.id.as_str()).collect()
}
fn reject(change: impl FnOnce(&mut Method), problem: Problem, field: Field) {
    let (mut m, s) = fixture();
    change(&mut m);
    let e = m.compile(&s).unwrap_err();
    assert_eq!((e.problem, e.field), (problem, field));
}
#[test]
fn merge_inspect_and_repeat() {
    let (m, s) = fixture();
    let p = m.compile(&s).unwrap();
    assert_eq!(order(&p), ["write", "test", "review"]);
    assert_eq!(p.definition(), &m);
    assert_eq!(p.stages().last(), Some(&m.stages[0]));
    assert_eq!(m.compile(&s), Ok(p));
}
#[test]
fn priority_changes_when_dependencies_clear() {
    let (mut m, s) = fixture();
    m.stages.push(Stage {
        id: "draft".into(),
        role: "builder".into(),
        outputs: vec!["draft".into()],
        ..Default::default()
    });
    m.stages[1].after = vec!["draft".into()];
    let mut gate = m.stages[0].gates[0].clone();
    gate.artifact = "draft".into();
    m.stages[0].gates.push(gate);
    m.stages.swap(2, 3);
    assert_eq!(
        order(&m.compile(&s).unwrap()),
        ["draft", "write", "test", "review"]
    );
}
#[test]
fn unrelated_even_if_listed_later() {
    reject(
        |m| {
            m.stages.rotate_left(1);
            m.stages[2].after.pop();
        },
        Problem::Unordered,
        Field::Gate,
    );
}
#[test]
fn invalid_references_and_cycles() {
    reject(
        |m| m.stages[0].role = "unknown".into(),
        Problem::Unknown,
        Field::RoleRef,
    );
    reject(
        |m| m.stages[0].after[1] = "ghost".into(),
        Problem::Unknown,
        Field::After,
    );
    reject(
        |m| m.stages[0].gates[0].artifact = "absent".into(),
        Problem::Unknown,
        Field::Gate,
    );
    reject(
        |m| m.stages[1].after.push("review".into()),
        Problem::Cycle,
        Field::After,
    );
    reject(
        |m| m.stages[1].after.push("write".into()),
        Problem::Cycle,
        Field::After,
    );
}
#[test]
fn no_ambiguous_definitions() {
    reject(
        |m| m.roles.push(m.roles[0].clone()),
        Problem::Duplicate,
        Field::Role,
    );
    reject(
        |m| m.stages[1].id = "test".into(),
        Problem::Duplicate,
        Field::Stage,
    );
    reject(
        |m| m.stages[1].outputs.push("suite".into()),
        Problem::Duplicate,
        Field::Output,
    );
    reject(
        |m| m.stages[0].after.push("write".into()),
        Problem::Duplicate,
        Field::After,
    );
    reject(
        |m| {
            let g = m.stages[0].gates[0].clone();
            m.stages[0].gates.push(g)
        },
        Problem::Duplicate,
        Field::Gate,
    );
    let (m, mut s) = fixture();
    s.push(s[0].clone());
    let e = m.compile(&s).unwrap_err();
    assert_eq!(
        (e.problem, e.field, e.index),
        (Problem::Duplicate, Field::Support, 2)
    );
}
#[test]
fn no_self_review_or_missing_evidence() {
    reject(
        |m| m.stages[0].role = "builder".into(),
        Problem::WrongDuty,
        Field::RoleRef,
    );
    reject(
        |m| {
            m.stages[0].gates.pop();
        },
        Problem::Unchecked,
        Field::Output,
    );
    reject(
        |m| m.stages[0].gates.clear(),
        Problem::WrongDuty,
        Field::RoleRef,
    );
    reject(
        |m| m.stages[0].gates[1].check.evidence.clear(),
        Problem::Invalid,
        Field::Gate,
    );
}
#[test]
fn each_role_must_support_its_own_requirements() {
    let (m, mut s) = fixture();
    let e = m.compile(&s[..1]).unwrap_err();
    assert_eq!(
        (e.problem, e.field, e.index),
        (Problem::Unsupported, Field::RoleRef, 0)
    );
    s[1].duty = Duty::Produce;
    assert_eq!(m.compile(&s).unwrap_err().problem, Problem::WrongDuty);
    reject(
        |m| m.stages[1].capabilities.push("inspect".into()),
        Problem::Unsupported,
        Field::Capability,
    );
    reject(
        |m| m.stages[0].constraints.push("offline".into()),
        Problem::Unsupported,
        Field::Constraint,
    );
}
#[test]
fn support_for_individual_halves_is_insufficient() {
    let (mut m, mut s) = fixture();
    s[1].checks.push(Check {
        criterion: "style".into(),
        evidence: "lint".into(),
    });
    m.stages[0].gates[1].check.evidence = "lint".into();
    let e = m.compile(&s).unwrap_err();
    assert_eq!(
        (e.problem, e.field, e.index, e.item),
        (Problem::Unsupported, Field::Gate, 0, Some(1))
    );
    s[1].checks.push(m.stages[0].gates[1].check.clone());
    assert!(m.compile(&s).is_ok());
}
#[test]
fn revisions_are_immutable_and_rechecked() {
    let (mut m, mut s) = fixture();
    let old = m.compile(&s).unwrap();
    m.stages[1].after.push("test".into());
    assert_eq!(old.revise(&m, &s).unwrap_err().problem, Problem::Revision);
    m.revision = 2;
    let next = old.revise(&m, &s).unwrap();
    assert_eq!(order(&next), ["test", "write", "review"]);
    assert_eq!(order(&old), ["write", "test", "review"]);
    assert_eq!(old.definition().revision, 1);
    assert!(old.definition().stages[1].after.is_empty());
    assert_eq!(
        next.revise(old.definition(), &s).unwrap_err().problem,
        Problem::Revision
    );
    s[0].capabilities.clear();
    assert_eq!(
        old.revise(&m, &s).unwrap_err().problem,
        Problem::Unsupported
    );
    m.id = "another".into();
    assert_eq!(old.revise(&m, &s).unwrap_err().problem, Problem::Revision);
    assert_eq!(next.definition().id, "feature");
}
#[test]
fn bounds_and_private_diagnostics() {
    reject(|m| m.revision = 0, Problem::Revision, Field::Revision);
    reject(|m| m.roles.clear(), Problem::Invalid, Field::Role);
    reject(|m| m.stages.clear(), Problem::Invalid, Field::Stage);
    reject(
        |m| m.roles[1].responsibility = "   ".into(),
        Problem::Invalid,
        Field::Responsibility,
    );
    reject(|m| m.id = "x".repeat(65), Problem::Invalid, Field::Method);
    reject(
        |m| m.stages[0].after = vec!["write".into(); 129],
        Problem::Limit,
        Field::After,
    );
    let (mut m, s) = fixture();
    m.purpose = "私".repeat(682) + "ab";
    m.id = "x".repeat(64);
    assert!(m.compile(&s).is_ok());
    m.purpose.push('z');
    assert_eq!(m.compile(&s).unwrap_err().field, Field::Purpose);
    m.purpose = "sensitive\ntext".into();
    let e = m.compile(&s).unwrap_err();
    assert_eq!(e.problem, Problem::Invalid);
    assert!(!format!("{e:?} {e}").contains("sensitive"));
}

#[test]
fn multiple_gates_and_following_production() {
    let (mut m, mut s) = fixture();
    let style = Check {
        criterion: "conventions".into(),
        evidence: "lint-log".into(),
    };
    s[1].checks.push(style.clone());
    m.stages[0].gates.push(Gate {
        artifact: "patch".into(),
        check: style,
    });
    m.stages.push(Stage {
        id: "describe".into(),
        role: "builder".into(),
        after: vec!["review".into()],
        outputs: vec!["notes".into()],
        ..Default::default()
    });
    // 后续检查沿用原有能力，让移除 style 只影响第一个检查阶段的第三项门槛。
    let notes_check = m.stages[0].gates[0].check.clone();
    m.stages.push(Stage {
        id: "read".into(),
        role: "qa".into(),
        after: vec!["describe".into()],
        gates: vec![Gate {
            artifact: "notes".into(),
            check: notes_check,
        }],
        ..Default::default()
    });
    let p = m.compile(&s).unwrap();
    assert_eq!(order(&p), ["write", "test", "review", "describe", "read"]);
    assert_eq!(p.stages().nth(2).unwrap().gates.len(), 3);
    s[1].checks.pop();
    let e = m.compile(&s).unwrap_err();
    assert_eq!(
        (e.problem, e.field, e.index, e.item),
        (Problem::Unsupported, Field::Gate, 0, Some(2))
    );
}

#[test]
fn malformed_product_support_is_also_rejected() {
    let (m, mut s) = fixture();
    s[0].capabilities.push(String::from("edit"));
    let e = m.compile(&s).unwrap_err();
    assert_eq!(
        (e.problem, e.field, e.index, e.item),
        (Problem::Duplicate, Field::SupportedCapability, 0, Some(1))
    );
    s[0].capabilities.pop();
    s[1].checks[0].evidence = "bad id".into();
    let e = m.compile(&s).unwrap_err();
    assert_eq!(
        (e.problem, e.field, e.index, e.item),
        (Problem::Invalid, Field::SupportedCheck, 1, Some(0))
    );
}
