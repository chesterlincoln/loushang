use super::*;
use crate::harnesswork::{
    Origin, Scope, Source, Step, WorkId,
    attempts::{Artifact, Proof, Reader},
    goal::{Request, Requirement, Route, Task},
    lifecycle::{Action as Control, Certificate, Decision},
};
use std::cell::Cell;

#[derive(Default)]
struct Product {
    interrupt: Cell<bool>,
}
impl Reader for Product {
    fn read(&self, _: &Source) -> Result<Proof, Issue> {
        Err(Issue::Missing)
    }
    fn current(&self, _: &WorkId) -> Result<Artifact, Issue> {
        Err(Issue::Missing)
    }
}
impl Supervisor for Product {
    fn certify(&self, head: &Receipt, c: &Command) -> Result<Certificate, Issue> {
        if self.interrupt.get() {
            panic!("no result");
        }
        Ok(Certificate {
            head: head.clone(),
            command: c.clone(),
            id: "ready".into(),
            decision: Decision::Ready,
        })
    }
}
impl Policy for Product {
    fn confirm(&self, state: &Checkpoint, a: &Action) -> Result<Approval, Issue> {
        let mut id = String::from("ok");
        id.reserve(65536);
        Ok(Approval {
            id,
            basis: state.snapshot.version.clone(),
            action: a.clone(),
            previous: None,
            feedback: None,
        })
    }
}

fn verify_alignment(s: &Series) {
    assert_eq!(s.history().len(), s.goal.history().len());
    for (i, (c, g)) in s.history().iter().zip(s.goal.history()).enumerate() {
        assert_eq!(&c.snapshot, g);
        assert_eq!(g.version.sequence(), i as u64);
        assert!(Arc::ptr_eq(&g.request, &c.snapshot.request));
        if let Some(op) = g.command.as_ref() {
            assert_eq!(s.find(op), Some(c));
        }
        if let Some(approval) = &c.approval {
            assert_eq!(approval.basis, s.history()[i - 1].snapshot.version);
            assert!(approval.id.capacity() < 1024);
        }
    }
}

#[test]
fn goal_and_series_keep_the_same_positions_when_start_unwinds() {
    let scope = Scope {
        product: "finance".into(),
        workspace: "shop".into(),
    };
    let mut ledger = Ledger::new(scope.clone()).unwrap();
    let evidence = Evidence::new(Product::default());
    let request = Request {
        text: "report".into(),
        requirements: vec![Requirement {
            id: "one".into(),
            text: "summary".into(),
            acceptance: "checked".into(),
        }],
    };
    let mut s = Series::new("one", request, 1, &ledger, &evidence).unwrap();
    let basis = s.current().snapshot.version.clone();
    let route = Route {
        basis: basis.clone(),
        method: "approval".into(),
        method_revision: 1,
        source: "origin".into(),
        context: "current".into(),
        limit: 1,
        tasks: ["produce", "audit"]
            .map(|id| Task {
                step: Step {
                    id: id.into(),
                    role: id.into(),
                },
                action: id.into(),
                evidence: "proof".into(),
            })
            .into(),
        origins: vec![Origin {
            store: "local".into(),
            session: "owner".into(),
            branch: "original".into(),
        }],
    };
    let prepared = s
        .apply(
            "prepare",
            &basis,
            Action::Edit(Change::Prepare {
                route: route.clone(),
                reason: "need".into(),
            }),
            &mut ledger,
            &evidence,
        )
        .unwrap();
    let confirmed = s
        .apply(
            "confirm",
            &prepared,
            Action::Edit(Change::Confirm {
                current: route.clone(),
                reviewer: "manager".into(),
            }),
            &mut ledger,
            &evidence,
        )
        .unwrap();
    let start = Command {
        operation: "start".into(),
        actor: "manager".into(),
        action: Control::Start,
    };
    let proposal = Action::Assign {
        input: Box::new(Assignment {
            current: route,
            work: WorkId {
                scope,
                id: "run".into(),
            },
            operation: "admit".into(),
            batch: "one".into(),
            binding: "first".into(),
        }),
        start: start.clone(),
    };
    evidence.reader().interrupt.set(true);
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            s.apply("assign", &confirmed, proposal, &mut ledger, &evidence)
        }))
        .is_err()
    );
    verify_alignment(&s);
    let assigned = s.current().snapshot.version.clone();
    let pending = s.current().pending.clone().unwrap();
    assert_eq!(ledger.find("admit"), Some(pending.admission));
    assert!(s.current().paused && pending.started.is_none() && pending.issue.is_none());
    evidence.reader().interrupt.set(false);
    s.apply(
        "activate",
        &assigned,
        Action::Activate(start),
        &mut ledger,
        &evidence,
    )
    .unwrap();
    verify_alignment(&s);
    assert!(
        s.find("assign")
            .unwrap()
            .pending
            .as_ref()
            .unwrap()
            .started
            .is_none()
    );
    assert_eq!(
        s.current().pending.as_ref().unwrap().started,
        ledger.find("start")
    );
}
