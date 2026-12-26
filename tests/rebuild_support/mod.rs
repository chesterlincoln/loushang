use loushang::harnesswork::{attempts::*, lifecycle::*, rebuild::*, *};
use std::cell::{Cell, RefCell};
pub fn admission() -> Admission {
    Admission {
        operation: "enroll".into(),
        work: WorkId {
            scope: Scope {
                product: "stock".into(),
                workspace: "north".into(),
            },
            id: "stock-2".into(),
        },
        target: "audit-year".into(),
        revision: 4,
        batch: "spring".into(),
        method: "count".into(),
        method_revision: 2,
        binding: "frozen-4".into(),
        steps: ["produce", "review"]
            .map(|id| Step {
                id: id.into(),
                role: id.into(),
            })
            .to_vec(),
        origins: ["one", "two"]
            .map(|s| Origin {
                store: "primary".into(),
                session: s.into(),
                branch: "main".into(),
            })
            .to_vec(),
    }
}
pub fn inventory(v: &str) -> Artifact {
    Artifact {
        id: "inventory".into(),
        version: v.into(),
    }
}
#[derive(Default)]
struct Live {
    reports: RefCell<Vec<Proof>>,
    current: RefCell<Option<Artifact>>,
    closing: Cell<Option<Decision>>,
}
impl Reader for Live {
    fn read(&self, s: &Source) -> Result<Proof, Issue> {
        self.reports
            .borrow()
            .iter()
            .find(|p| p.source == *s)
            .cloned()
            .ok_or(Issue::Missing)
    }
    fn current(&self, _: &WorkId) -> Result<Artifact, Issue> {
        self.current.borrow().clone().ok_or(Issue::Missing)
    }
}
impl Supervisor for Live {
    fn certify(&self, h: &Receipt, c: &Command) -> Result<Certificate, Issue> {
        Ok(Certificate {
            head: h.clone(),
            command: c.clone(),
            id: "certificate".into(),
            decision: self.closing.get().unwrap_or(Decision::Ready),
        })
    }
}
pub struct Store {
    pub ledger: [u8; 16],
    pub work: WorkId,
    pub items: Vec<Observation>,
    pub reads: Cell<usize>,
    pub issue: Option<Issue>,
    pub artifact: Option<Artifact>,
    pub bind: Admission,
}
impl Store {
    fn value<T>(&self, x: T) -> Original<T> {
        Original {
            ledger: self.ledger,
            work: self.work.clone(),
            value: x,
        }
    }
}
impl ArchiveReader for Store {
    fn admission(&self, _: &WorkId) -> Result<Original<Admission>, Issue> {
        Ok(self.value(self.bind.clone()))
    }
    fn read(&self, s: &Source) -> Result<Original<Observation>, Issue> {
        self.reads.set(self.reads.get() + 1);
        if let Some(e) = self.issue {
            return Err(e);
        }
        let i = usize::try_from(s.position - 1).map_err(|_| Issue::Corrupt)?;
        self.items
            .get(i)
            .cloned()
            .map(|x| self.value(x))
            .ok_or(Issue::Missing)
    }
    fn current(&self, _: &WorkId) -> Result<Original<Artifact>, Issue> {
        self.artifact
            .clone()
            .map(|x| self.value(x))
            .ok_or(Issue::Missing)
    }
}
pub struct Rig {
    pub book: Ledger,
    pub head: Receipt,
    pub store: Store,
    src: Evidence<Live>,
}
impl Rig {
    pub fn new() -> Self {
        let a = admission();
        let mut book = Ledger::new(a.work.scope.clone()).unwrap();
        let head = book.accept(a.clone()).unwrap();
        let store = Store {
            ledger: book.archive_id(),
            work: a.work.clone(),
            items: vec![],
            reads: Cell::new(0),
            issue: None,
            artifact: None,
            bind: a,
        };
        Self {
            book,
            head,
            store,
            src: Evidence::new(Live::default()),
        }
    }
    pub fn capture(&self) -> Frame {
        self.book.capture(&self.head).unwrap()
    }
    pub fn control(&mut self, x: Action) -> Receipt {
        let command = Command {
            operation: format!("c-{}", self.head.sequence()),
            actor: "owner".into(),
            action: x,
        };
        let Change::Applied(r) = self.book.control(&self.head, command, &self.src).unwrap() else {
            panic!()
        };
        self.head = r.clone();
        r
    }
    pub fn close(&mut self, d: Decision) {
        self.src.reader().closing.set(Some(d));
        self.control(Action::Close);
    }
    pub fn attempt(&mut self, subject: Option<Receipt>) -> Receipt {
        let last = self.head.sequence();
        let actor = if subject.is_some() {
            "reviewer"
        } else {
            "worker"
        };
        let a = Attempt {
            operation: format!("a-{last}"),
            step: if subject.is_some() {
                "review"
            } else {
                "produce"
            }
            .into(),
            actor: actor.into(),
            effect: format!("effect-{last}"),
            subject,
        };
        self.head = self.book.attempt(&self.head, a, &self.src).unwrap();
        self.head.clone()
    }
    pub fn report(&mut self, attempt: &Receipt, finding: Finding) -> Receipt {
        let index = attempt.sequence() as usize;
        let Event::Attempted(a) = self.book.history(&self.store.work).unwrap()[index]
            .event()
            .clone()
        else {
            panic!()
        };
        let source = Source {
            work: self.store.work.clone(),
            origin: self.store.bind.origins[usize::from(a.subject.is_some())].clone(),
            position: 1 + self.store.items.len() as u64,
            version: format!("v-{index}"),
        };
        let link = self
            .book
            .link(
                &self.head,
                Link {
                    operation: format!("l-{index}"),
                    step: a.step,
                    source: source.clone(),
                },
            )
            .unwrap();
        let result = match &finding {
            Finding::Produced(x) => {
                self.src.reader().current.replace(Some(x.clone()));
                self.store.artifact = Some(x.clone());
                ObservationResult::Produced(x.clone())
            }
            Finding::Checked { artifact, verdict } => ObservationResult::Checked {
                artifact: artifact.clone(),
                verdict: *verdict,
            },
            Finding::Failed(e) => ObservationResult::Failed(*e),
            Finding::Stopped { cancel, dispatched } => ObservationResult::Stopped {
                cancel: cancel.sequence(),
                dispatched: *dispatched,
            },
            _ => panic!(),
        };
        self.store.items.push(Observation {
            source: source.clone(),
            attempt: attempt.sequence(),
            actor: a.actor.clone(),
            effect: a.effect.clone(),
            subject: a.subject.as_ref().map(Receipt::sequence),
            result,
        });
        self.src.reader().reports.borrow_mut().push(Proof {
            source,
            attempt: attempt.clone(),
            actor: a.actor,
            effect: a.effect,
            subject: a.subject,
            finding,
        });
        self.head = self
            .book
            .report(
                &link,
                Report {
                    operation: format!("r-{index}"),
                    attempt: attempt.clone(),
                    link: link.clone(),
                },
                &self.src,
            )
            .unwrap();
        self.head.clone()
    }
    pub fn finish(&mut self, subject: Option<Receipt>, finding: Finding) -> Receipt {
        let a = self.attempt(subject);
        self.control(Action::Dispatch(a.clone()));
        self.report(&a, finding)
    }
}
pub fn completed() -> Rig {
    let mut r = Rig::new();
    r.control(Action::Start);
    r.finish(None, Finding::Failed(Failure::Execution));
    for (v, verdict) in [("r1", Verdict::Rejected), ("r2", Verdict::Passed)] {
        let prod = r.finish(None, Finding::Produced(inventory(v)));
        r.finish(
            Some(prod),
            Finding::Checked {
                artifact: inventory(v),
                verdict,
            },
        );
    }
    r.close(Decision::Settled);
    r
}
