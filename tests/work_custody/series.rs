use super::*;
use attempts::*;
use goal::{self, series::*};
use lifecycle::{Action as Control, Certificate, Command, Decision, Outcome, Supervisor};
use std::cell::Cell;
#[derive(Default)]
struct Authority {
    deny: Cell<bool>,
    crash: Cell<bool>,
}
impl Reader for Authority {
    fn read(&self, _: &Source) -> Result<Proof, Issue> {
        Err(Issue::Missing)
    }
    fn current(&self, _: &WorkId) -> Result<Artifact, Issue> {
        Err(Issue::Missing)
    }
}
impl Supervisor for Authority {
    fn certify(&self, h: &Receipt, c: &Command) -> Result<Certificate, Issue> {
        if self.crash.replace(false) {
            panic!("activation interrupted")
        }
        Ok(Certificate {
            head: h.clone(),
            command: c.clone(),
            id: "control".into(),
            decision: if c.action == Control::Close {
                Decision::CancelSettled
            } else {
                Decision::Ready
            },
        })
    }
}
impl Policy for Authority {
    fn confirm(&self, c: &Checkpoint, a: &Action) -> Result<Approval, Issue> {
        if self.deny.get() {
            return Err(Issue::Denied);
        }
        Ok(Approval {
            id: "allow".into(),
            basis: c.snapshot.version.clone(),
            action: a.clone(),
            previous: None,
            feedback: None,
        })
    }
}
fn command(op: &str, a: Control) -> Command {
    Command {
        operation: op.into(),
        actor: "operator".into(),
        action: a,
    }
}

#[test]
fn assignment_interruption_activation_then_record_after_close() {
    let (mut b, key) = original();
    let src = Evidence::new(Authority::default());
    let request = goal::Request {
        text: "count stock".into(),
        requirements: vec![goal::Requirement {
            id: "r".into(),
            text: "all items".into(),
            acceptance: "double checked".into(),
        }],
    };
    let mut s = Series::new("stock", request, 1, &b, &src).unwrap();
    let basis = s.current().snapshot.version.clone();
    let route = goal::Route {
        basis: basis.clone(),
        method: "verify".into(),
        method_revision: 1,
        source: "catalog".into(),
        context: "spring".into(),
        limit: 1,
        tasks: ["count", "review"]
            .map(|id| goal::Task {
                step: Step {
                    id: id.into(),
                    role: id.into(),
                },
                action: id.into(),
                evidence: "log".into(),
            })
            .into(),
        origins: vec![origin()],
    };
    let prepared = s
        .apply(
            "prepare",
            &basis,
            Action::Edit(goal::Change::Prepare {
                route: route.clone(),
                reason: "requested".into(),
            }),
            &mut b,
            &src,
        )
        .unwrap();
    let confirmed = s
        .apply(
            "confirm",
            &prepared,
            Action::Edit(goal::Change::Confirm {
                current: route.clone(),
                reviewer: "manager".into(),
            }),
            &mut b,
            &src,
        )
        .unwrap();
    let start = command("start", Control::Start);
    let assign = Action::Assign {
        input: Box::new(goal::Assignment {
            current: route,
            work: key.work.clone(),
            operation: "admit".into(),
            batch: "first".into(),
            binding: "stock".into(),
        }),
        start: start.clone(),
    };
    let d = Storage::new();
    let mut j = d.reserve(&mut b, &key).unwrap();
    src.reader().deny.set(true);
    assert_eq!(
        s.apply("deny", &confirmed, assign.clone(), &mut b, &src),
        Err(goal::Error::Work(Error::Evidence(Issue::Denied)))
    );
    assert!(s.find("deny").is_none() && b.find("admit").is_none());
    assert_eq!(j.status(), Status::Ready);
    src.reader().deny.set(false);
    src.reader().crash.set(true);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        s.apply("assign", &confirmed, assign, &mut b, &src)
    }));
    assert!(result.is_err());
    let original = s.find("assign").unwrap();
    let pending = original.pending.as_ref().unwrap();
    assert!(pending.started.is_none() && original.paused);
    let first = store(&mut j, &b, &pending.admission);
    assert_eq!(first.sequence, 0);
    let version = original.snapshot.version.clone();
    let active = s
        .apply("activate", &version, Action::Activate(start), &mut b, &src)
        .unwrap();
    let mut h = s
        .current()
        .pending
        .as_ref()
        .unwrap()
        .started
        .clone()
        .unwrap();
    assert_eq!(store(&mut j, &b, &h).sequence, 1);
    for cmd in [
        command("cancel", Control::Cancel),
        command("close", Control::Close),
    ] {
        let lifecycle::Change::Applied(next) = b.control(&h, cmd, &src).unwrap() else {
            panic!()
        };
        h = next;
        store(&mut j, &b, &h);
    }
    assert_eq!(j.status(), Status::Confirmed(b.capture(&h).unwrap().mark));
    assert_eq!(h.sequence(), 6);
    s.apply("record", &active, Action::Record(h), &mut b, &src)
        .unwrap();
    assert_eq!(
        s.current().previous.as_ref().unwrap().outcome,
        Outcome::Cancelled
    );
    drop(j);
    let cold = d.open(&key, Some(&first)).unwrap();
    assert_eq!(cold.find("close").unwrap().sequence(), 6);
    assert_eq!(cold.find("start").unwrap().sequence(), 1);
}
