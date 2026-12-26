use super::*;

fn reserved(s: &str) -> String {
    let mut input = String::with_capacity(65536);
    input.push_str(s);
    input
}

#[test]
fn history_drops_spare_capacity_in_nested_inputs() {
    let scope = Scope {
        product: reserved("product"),
        workspace: reserved("workspace"),
    };
    let mut items = Vec::with_capacity(4096);
    items.push(Requirement {
        id: reserved("item"),
        text: reserved("任务"),
        acceptance: reserved("证据"),
    });
    let mut g = Goal::new(
        scope,
        "goal",
        Request {
            text: reserved("需求"),
            requirements: items,
        },
    )
    .unwrap();
    assert!(g.scope.product.capacity() < 1024);
    let request = &g.current().request;
    assert!(request.text.capacity() < 1024);
    assert!(request.requirements.capacity() < 16);
    assert!(request.requirements[0].text.capacity() < 1024);

    let first = g.current().version.clone();
    let mut tasks = Vec::with_capacity(4096);
    tasks.push(Task {
        step: Step {
            id: reserved("step"),
            role: reserved("role"),
        },
        action: reserved("撰写"),
        evidence: reserved("文档"),
    });
    let route = Route {
        basis: first.clone(),
        method: reserved("plan"),
        method_revision: 1,
        source: reserved("catalog"),
        context: reserved("project"),
        limit: 1,
        tasks,
        origins: vec![Origin {
            store: reserved("store"),
            session: reserved("session"),
            branch: reserved("main"),
        }],
    };
    let v = g
        .edit(
            "prepare",
            &first,
            Change::Prepare {
                route,
                reason: reserved("确认范围"),
            },
        )
        .unwrap();
    let Change::Prepare { route, reason } = g.current().change.as_deref().unwrap() else {
        panic!()
    };
    assert!(reason.capacity() < 1024);
    assert!(route.tasks.capacity() < 16);
    assert!(route.tasks[0].step.id.capacity() < 1024);
    assert!(route.origins[0].session.capacity() < 1024);
    let mut current = route.clone();
    let v = g
        .edit(
            "approve",
            &v,
            Change::Confirm {
                current: current.clone(),
                reviewer: reserved("owner"),
            },
        )
        .unwrap();
    current.tasks.reserve(4096);
    current.tasks[0].action.reserve(65536);
    let mut ledger = Ledger::new(g.scope.clone()).unwrap();
    let input = Assignment {
        current,
        work: WorkId {
            scope: g.scope.clone(),
            id: reserved("work"),
        },
        operation: reserved("op"),
        batch: reserved("batch"),
        binding: reserved("binding"),
    };
    let result = g.assign("dispatch", &v, input, &mut ledger).unwrap();
    assert!(matches!(result, Disposition::Admitted(_)));
    let saved = g.current().assignment.as_ref().unwrap();
    assert!(saved.binding.capacity() < 1024);
    assert!(saved.current.tasks.capacity() < 16);
    assert!(saved.current.tasks[0].action.capacity() < 1024);
}

#[test]
fn byte_limits_allow_multiline_but_reject_control_characters() {
    let label = "中".repeat(682) + "\t\n";
    let mut r = Request {
        text: "文".repeat(2730) + "\nX",
        requirements: vec![Requirement {
            id: "x".repeat(128),
            text: label.clone(),
            acceptance: label,
        }],
    };
    assert!(changes::valid(&r));
    r.requirements[0].acceptance.push('x');
    assert!(!changes::valid(&r));
    r.requirements[0].acceptance = "check\u{007f}".into();
    assert!(!changes::valid(&r));
    r.requirements[0].acceptance = "check".into();
    r.text.push('x');
    assert!(!changes::valid(&r));
}
