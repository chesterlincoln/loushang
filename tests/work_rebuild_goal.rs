use loushang::harnesswork::{
    attempts::*,
    goal::{self, series::*},
    lifecycle::{self, Action as Control, Certificate, Command, Decision, Phase, Supervisor},
    *,
};
use std::cell::Cell;
#[derive(Default)]
struct Host(Cell<bool>);
impl Reader for Host {
    fn read(&self, _: &Source) -> Result<Proof, Issue> {
        Err(Issue::Missing)
    }
    fn current(&self, _: &WorkId) -> Result<Artifact, Issue> {
        Err(Issue::Missing)
    }
}
impl Supervisor for Host {
    fn certify(&self, h: &Receipt, c: &Command) -> Result<Certificate, Issue> {
        if !self.0.get() {
            return Err(Issue::Busy);
        }
        let decision = match c.action {
            Control::Start => Decision::Ready,
            Control::Close => Decision::CancelSettled,
            _ => return Err(Issue::Denied),
        };
        Ok(Certificate {
            head: h.clone(),
            command: c.clone(),
            decision,
            id: "sample".into(),
        })
    }
}
impl Policy for Host {
    fn confirm(&self, c: &Checkpoint, a: &Action) -> Result<Approval, Issue> {
        Ok(Approval {
            id: "decision".into(),
            basis: c.snapshot.version.clone(),
            action: a.clone(),
            previous: None,
            feedback: None,
        })
    }
}
fn command(op: &str, action: Control) -> Command {
    Command {
        operation: op.into(),
        actor: "lead".into(),
        action,
    }
}
#[test]
fn isolated_admission_and_terminal_remain_under_original_series() {
    let scope = Scope {
        product: "stock".into(),
        workspace: "east".into(),
    };
    let mut book = Ledger::new(scope.clone()).unwrap();
    let src = Evidence::new(Host::default());
    let request = goal::Request {
        text: "inventory".into(),
        requirements: vec![goal::Requirement {
            id: "quantity".into(),
            text: "count".into(),
            acceptance: "reviewed".into(),
        }],
    };
    let mut series = Series::new("audit", request, 2, &book, &src).unwrap();
    let basis = series.current().snapshot.version.clone();
    let route = goal::Route {
        basis: basis.clone(),
        method: "audit".into(),
        method_revision: 1,
        source: "frozen".into(),
        context: "audit-1".into(),
        limit: 1,
        tasks: ["produce", "review"]
            .map(|s| goal::Task {
                step: Step {
                    id: s.into(),
                    role: s.into(),
                },
                action: "inspect".into(),
                evidence: "report".into(),
            })
            .to_vec(),
        origins: vec![Origin {
            store: "stock".into(),
            session: "s1".into(),
            branch: "main".into(),
        }],
    };
    let proposal = series
        .apply(
            "prepare",
            &basis,
            Action::Edit(goal::Change::Prepare {
                route: route.clone(),
                reason: "audit".into(),
            }),
            &mut book,
            &src,
        )
        .unwrap();
    let approved = series
        .apply(
            "confirm",
            &proposal,
            Action::Edit(goal::Change::Confirm {
                current: route.clone(),
                reviewer: "finance".into(),
            }),
            &mut book,
            &src,
        )
        .unwrap();
    let input = Box::new(goal::Assignment {
        current: route,
        operation: "accept".into(),
        work: WorkId {
            scope,
            id: "w1".into(),
        },
        batch: "b1".into(),
        binding: "spec".into(),
    });
    let assigned = series
        .apply(
            "assign",
            &approved,
            Action::Assign {
                input,
                start: command("initial", Control::Start),
            },
            &mut book,
            &src,
        )
        .unwrap();
    let pending = series.current().pending.clone().unwrap();
    assert_eq!(pending.issue, Some(Error::Evidence(Issue::Busy)));
    assert!(pending.started.is_none());
    let f = book.capture(&pending.admission).unwrap();
    let cold = rebuild::Readback::open(&f.mark, &f.bytes).unwrap();
    let zero = cold.find("accept").unwrap();
    assert_eq!(cold.history().len(), 1);
    assert_eq!(cold.view().unwrap().lifecycle().phase, Phase::Unmanaged);
    assert_eq!(cold.view().unwrap().admission().operation, "accept");
    assert_eq!(
        book.control(zero, command("bypass", Control::Start), &src),
        Err(Error::Foreign)
    );
    assert_eq!(
        series.apply(
            "record",
            &assigned,
            Action::Record(zero.clone()),
            &mut book,
            &src
        ),
        Err(goal::Error::Phase)
    );
    assert_eq!(series.current().pending.as_ref(), Some(&pending));
    assert_eq!(series.current().used, 1);
    src.reader().0.set(true);
    let active = series
        .apply(
            "activate",
            &assigned,
            Action::Activate(command("explicit", Control::Start)),
            &mut book,
            &src,
        )
        .unwrap();
    let start = book.find("explicit").unwrap();
    let lifecycle::Change::Applied(cancel) = book
        .control(&start, command("cancel", Control::Cancel), &src)
        .unwrap()
    else {
        panic!()
    };
    let lifecycle::Change::Applied(end) = book
        .control(&cancel, command("close", Control::Close), &src)
        .unwrap()
    else {
        panic!()
    };
    let f = book.capture(&end).unwrap();
    let cold = rebuild::Readback::open(&f.mark, &f.bytes).unwrap();
    let terminal = cold.find("close").unwrap();
    assert_eq!(terminal.sequence(), end.sequence());
    assert_ne!(terminal, &end);
    assert_eq!(
        series.apply(
            "record",
            &active,
            Action::Record(terminal.clone()),
            &mut book,
            &src
        ),
        Err(goal::Error::Foreign)
    );
    assert!(series.current().pending.is_some());
    assert!(series.find("record").is_none());
    series
        .apply("record", &active, Action::Record(end), &mut book, &src)
        .unwrap();
    assert!(series.current().pending.is_none());
    assert_eq!(
        series.current().previous.as_ref().unwrap().assigned,
        assigned
    );
}
