//! 单工作、固定方法、按调用预留交接，合成原库和签收方。无外部副作用。
use loushang::harnesswork::{attempts::*, lifecycle::*, *};
use loushang::result_status::{Confirmation, Product};
use std::cell::{Cell, RefCell};

pub struct Desk {
    pub ledger: Ledger,
    pub head: Receipt,
    pub src: Evidence<Archive>,
    origins: Vec<Origin>,
}
pub struct Archive {
    work: WorkId,
    pub proofs: RefCell<Vec<Proof>>,
    pub current: RefCell<Result<Artifact, Issue>>,
    pub receipt: RefCell<Result<Option<Confirmation>, Issue>>,
    pub queries: Cell<usize>,
    pub reads: Cell<usize>,
    pub versions: Cell<usize>,
    cancelled: Cell<bool>,
}
impl Archive {
    fn query<T: Clone>(
        &self,
        work: &WorkId,
        counter: &Cell<usize>,
        value: &RefCell<Result<T, Issue>>,
    ) -> Result<T, Issue> {
        counter.set(counter.get() + 1);
        self.check_work(work)?;
        value.borrow().clone()
    }

    fn check_work(&self, work: &WorkId) -> Result<(), Issue> {
        if *work != self.work {
            return Err(Issue::Denied);
        }
        Ok(())
    }
}
impl Reader for Archive {
    fn read(&self, source: &Source) -> Result<Proof, Issue> {
        self.reads.set(self.reads.get() + 1);
        self.proofs
            .borrow()
            .iter()
            .find(|p| p.source == *source)
            .cloned()
            .ok_or(Issue::Missing)
    }
    fn current(&self, work: &WorkId) -> Result<Artifact, Issue> {
        self.query(work, &self.versions, &self.current)
    }
}
impl Product for Archive {
    fn confirmation(&self, work: &WorkId) -> Result<Option<Confirmation>, Issue> {
        self.query(work, &self.queries, &self.receipt)
    }
}
impl Supervisor for Archive {
    fn certify(&self, head: &Receipt, command: &Command) -> Result<Certificate, Issue> {
        self.check_work(head.work())?;
        if command.actor != "owner" {
            return Err(Issue::Denied);
        }
        let decision = match command.action {
            Action::Start | Action::Resume | Action::Dispatch(_) => Decision::Ready,
            Action::Close if self.cancelled.get() => Decision::CancelSettled,
            Action::Close => Decision::Settled,
            _ => return Err(Issue::Unsupported),
        };
        Ok(Certificate {
            head: head.clone(),
            command: command.clone(),
            id: format!("cert-{}", head.sequence()),
            decision,
        })
    }
}
pub fn artifact() -> Artifact {
    Artifact {
        id: "analysis".into(),
        version: "first".into(),
    }
}
impl Desk {
    pub fn accepted() -> Result<Self, Error> {
        let scope = Scope {
            workspace: "lab".into(),
            product: "audit".into(),
        };
        let work = WorkId {
            scope: scope.clone(),
            id: "summary".into(),
        };
        let sessions = match std::env::var_os("ORIGINS")
            .unwrap_or_else(|| "solo".into())
            .to_str()
        {
            Some("solo") => vec!["writing"],
            Some("split") => vec!["writing", "reading"],
            _ => return Err(Error::Invalid),
        };
        let origins: Vec<_> = sessions
            .into_iter()
            .map(|session| Origin {
                store: "local".into(),
                session: session.into(),
                branch: "trunk".into(),
            })
            .collect();
        let mut ledger = Ledger::new(scope)?;
        let head = ledger.accept(Admission {
            work: work.clone(),
            operation: "admit".into(),
            target: "scope".into(),
            revision: 1,
            batch: "one".into(),
            method: "analysis".into(),
            method_revision: 1,
            binding: "frozen".into(),
            origins: origins.clone(),
            steps: ["author", "reviewer"]
                .into_iter()
                .map(|id| Step {
                    id: id.into(),
                    role: id.into(),
                })
                .collect(),
        })?;
        let src = Evidence::new(Archive {
            work,
            proofs: RefCell::default(),
            current: RefCell::new(Err(Issue::Missing)),
            receipt: RefCell::new(Ok(None)),
            queries: Cell::default(),
            reads: Cell::default(),
            versions: Cell::default(),
            cancelled: Cell::default(),
        });
        Ok(Self {
            ledger,
            head,
            src,
            origins,
        })
    }
    pub fn open() -> Result<Self, Error> {
        let mut desk = Self::accepted()?;
        desk.control(Action::Start)?;
        Ok(desk)
    }
    pub fn control(&mut self, action: Action) -> Result<(), Error> {
        let cancel = action == Action::Cancel;
        let cmd = Command {
            operation: format!("do-{}", self.head.sequence()),
            actor: "owner".into(),
            action,
        };
        let Change::Applied(next) = self.ledger.control(&self.head, cmd, &self.src)? else {
            return Err(Error::Conflict);
        };
        self.head = next;
        if cancel {
            self.src.reader().cancelled.set(true);
        }
        Ok(())
    }
    pub fn begin(&mut self, subject: Option<Receipt>) -> Result<Receipt, Error> {
        let role = if subject.is_some() {
            "reviewer"
        } else {
            "author"
        };
        let attempt = Attempt {
            step: role.into(),
            actor: role.into(),
            operation: format!("ask-{role}-{}", self.head.sequence()),
            effect: format!("effect-{role}-{}", self.head.sequence()),
            subject,
        };
        let intent = self.ledger.attempt(&self.head, attempt, &self.src)?;
        self.head = intent.clone();
        self.control(Action::Dispatch(intent.clone()))?;
        Ok(intent)
    }
    pub fn finish(&mut self, intent: Receipt, finding: Finding) -> Result<(), Error> {
        let e = self
            .ledger
            .history(self.head.work())?
            .get(intent.sequence() as usize)
            .filter(|e| e.receipt() == &intent)
            .ok_or(Error::Foreign)?;
        let Event::Attempted(a) = e.event() else {
            return Err(Error::Phase);
        };
        let p = self.src.reader();
        let i = p.proofs.borrow().len();
        let source = Source {
            work: self.head.work().clone(),
            origin: self.origins[i % self.origins.len()].clone(),
            position: 1 + (i / self.origins.len()) as u64,
            version: format!("record-{i}"),
        };
        if let Finding::Produced(x) = &finding {
            *p.current.borrow_mut() = Ok(x.clone());
        }
        p.proofs.borrow_mut().push(Proof {
            attempt: intent.clone(),
            actor: a.actor.clone(),
            effect: a.effect.clone(),
            subject: a.subject.clone(),
            source: source.clone(),
            finding,
        });
        let link = Link {
            operation: format!("link-{i}"),
            step: a.step.clone(),
            source,
        };
        self.head = self.ledger.link(&self.head, link)?;
        let report = Report {
            operation: format!("report-{i}"),
            attempt: intent,
            link: self.head.clone(),
        };
        self.head = self.ledger.report(&self.head, report, &self.src)?;
        Ok(())
    }
    pub fn produce(&mut self) -> Result<(), Error> {
        let a = self.begin(None)?;
        self.finish(a, Finding::Produced(artifact()))
    }
    pub fn complete() -> Result<Self, Error> {
        let mut desk = Self::open()?;
        desk.produce()?;
        let a = desk.begin(Some(desk.head.clone()))?;
        desk.finish(
            a,
            Finding::Checked {
                artifact: artifact(),
                verdict: Verdict::Passed,
            },
        )?;
        let check = desk.head.clone();
        desk.control(Action::Close)?;
        let proof = Confirmation {
            close: desk.head.clone(),
            check,
            artifact: artifact(),
        };
        *desk.src.reader().receipt.borrow_mut() = Ok(Some(proof));
        Ok(desk)
    }
}
