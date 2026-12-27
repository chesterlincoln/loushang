//! Trusted setup, scripted executor and failures. Not consumer operations.
use super::*;
use std::fs::{self, DirBuilder};
use std::os::unix::fs::DirBuilderExt;

#[derive(Serialize, Deserialize, Copy, Clone)]
pub enum Route {
    NoReply,
    Rejected,
    Archive,
    Cancelled,
    Failed,
    Online,
}

pub struct Lab(Root);

pub struct Ready {
    writer: Session,
    host: Lab,
    id: String,
}

pub(super) fn binding() -> Binding {
    Binding {
        session: "box".into(),
        product: "archive".into(),
        workspace: "invoices".into(),
        model: "offline".into(),
    }
}

fn approve(writer: &mut Session) -> Result<(), Error> {
    let call = "archive.7".to_owned();
    let entries = [
        Action::Begin {
            prompt: "归档".into(),
        },
        Action::Assistant {
            text: String::new(),
            calls: vec![call.clone()],
        },
        Action::Propose {
            call,
            summary: "归档第七项".into(),
            version: "v1".into(),
            expires: 20,
        },
        Action::Decide {
            proposal: 3,
            approve: true,
            version: "v1".into(),
            now: 3,
        },
    ];
    for (i, entry) in entries.into_iter().enumerate() {
        let receipt = writer.apply(&i.to_string(), entry)?;
        if i == 3 && !receipt.permits_execution() {
            return Err(Error::State);
        }
    }
    Ok(())
}

impl Lab {
    fn create(root: &Path) -> Result<Root, Error> {
        let db = Root::lock(root)?;
        if fs::read_dir(root).map_err(|_| Error::Io)?.next().is_some() {
            return Err(Error::Conflict);
        }
        for name in ["sessions", "project", "depot"] {
            DirBuilder::new()
                .mode(0o700)
                .create(db.path(name))
                .map_err(|_| Error::Io)?;
        }
        db.save("owner", &())?;
        Ok(db)
    }

    pub fn approve(root: &Path, route: Route) -> Result<Ready, Error> {
        let db = Self::create(root)?;
        let mut writer = db.sessions()?.create(binding())?;
        approve(&mut writer)?;
        let execution = writer.take_execution()?;
        let id = Self::keep(&db, &mut writer, execution, route)?;
        Ok(Ready {
            writer,
            host: Lab(db),
            id,
        })
    }

    fn keep(
        db: &Root,
        writer: &mut Session,
        execution: super::super::Execution,
        route: Route,
    ) -> Result<String, Error> {
        let approval = db.snapshot()?.history_checkpoint(execution.decision())?;
        let id = crate::harness::identity::allocate()?.to_string();
        let deposit = Deposit {
            nonce: crate::harness::identity::allocate()?.to_string(),
            intent: Intent {
                id: id.clone(),
                approval,
            },
            stage: Stage::Reserved,
        };
        if deposit.intent.order().call != execution.call() {
            return Err(Error::Stale);
        }
        writer.verify_owner()?;
        Self::reserve(db, deposit, route)?;
        drop(execution);
        Ok(id)
    }

    fn reserve(db: &Root, deposit: Deposit, route: Route) -> Result<(), Error> {
        db.save("depot/claim", &deposit)?;
        let book = Registry {
            format: 1,
            origins: db.origins()?,
            digest: deposit.digest()?,
            original: db.claim()?,
            history: deposit.intent.approval.clone(),
            expected: deposit.intent,
            route,
            dispatch: true,
            read: true,
            maintenance: true,
            receipt: None,
        };
        db.save("book", &book)
    }

    pub fn open(root: &Path) -> Result<Self, Error> {
        Ok(Self(Root::lock(root)?))
    }

    pub fn observer(&self) -> Observer<'_> {
        Observer(&self.0)
    }

    pub fn executor(&self, owner: File) -> Result<Executor<'_>, Error> {
        let book = self.0.registry()?;
        book.authorize(&owner)?;
        Ok(Executor(&self.0, owner))
    }

    fn update(&self, change: impl FnOnce(&mut Registry)) -> Result<(), Error> {
        let mut book = self.0.registry()?;
        change(&mut book);
        self.0.save("book", &book)
    }

    pub fn withdraw_read(&self) -> Result<(), Error> {
        self.update(|book| book.read = false)
    }

    pub fn revoke_executor(&self) -> Result<(), Error> {
        self.update(|book| book.maintenance = false)
    }

    pub fn note(&self) -> Result<(), Error> {
        let mut book = self.0.registry()?;
        if !book.read {
            return Err(Error::Denied);
        }
        self.0.check(&book, &book.expected.id)?;
        if book.receipt.is_some() {
            return Err(Error::State);
        }
        let mut writer = self.0.resume(&book)?;
        writer.apply(
            "memo",
            Action::Note {
                note: "我猜没有启动".into(),
            },
        )?;
        self.0.publish(&mut book)
    }

    fn stage(&self, book: &mut Registry, stage: Stage) -> Result<(), Error> {
        let mut deposit = self.0.deposit(book)?;
        deposit.stage = stage;
        self.0.save("depot/claim", &deposit)?;
        book.original = self.0.claim()?;
        book.digest = deposit.digest()?;
        self.0.save("book", book)
    }

    // The test clock can advance only the original script, never choose an outcome.
    pub fn tick(&self) -> Result<(), Error> {
        let mut book = self.0.registry()?;
        self.0.check(&book, &book.expected.id)?;
        let next = self.0.deposit(&book)?.stage.next(book.route)?;
        self.stage(&mut book, next)
    }
}

impl Stage {
    fn next(self, route: Route) -> Result<Self, Error> {
        use Stage::*;
        Ok(match self {
            Reserved => Finished {
                sent: false,
                outcome: Disposition::NotStarted,
                cleaned: false,
            },
            Started => {
                let outcome = match route {
                    Route::Cancelled => Disposition::Cancelled,
                    Route::Failed => Disposition::Failed,
                    _ => Disposition::Succeeded,
                };
                Finished {
                    sent: true,
                    outcome,
                    cleaned: false,
                }
            }
            Finished {
                sent,
                outcome,
                cleaned: false,
            } => Finished {
                sent,
                outcome,
                cleaned: true,
            },
            _ => return Err(Error::State),
        })
    }
}

impl Ready {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn revoke(&self) -> Result<(), Error> {
        self.host.update(|book| book.dispatch = false)
    }

    fn fence(&mut self) -> Result<Registry, Error> {
        let mut book = self.host.0.registry()?;
        if !book.dispatch || !book.maintenance {
            return Err(Error::Denied);
        }
        self.host.0.check(&book, &self.id)?;
        self.writer.verify_owner()?;
        if self.host.0.deposit(&book)?.stage != Stage::Reserved {
            return Err(Error::State);
        }
        self.host.stage(&mut book, Stage::Fence)?;
        Ok(book)
    }

    pub fn dispatch(mut self) -> Result<(), Error> {
        let mut book = self.fence()?;
        match book.route {
            Route::NoReply => return Ok(()),
            Route::Rejected => {
                return self.host.stage(
                    &mut book,
                    Stage::Finished {
                        sent: true,
                        outcome: Disposition::NotStarted,
                        cleaned: false,
                    },
                );
            }
            _ => self.host.stage(&mut book, Stage::Started)?,
        }
        if matches!(book.route, Route::Online) {
            self.online()?;
        }
        Ok(())
    }

    fn online(&mut self) -> Result<(), Error> {
        self.host.tick()?;
        self.host.tick()?;
        let mut book = self.host.0.registry()?;
        let receipt = self.writer.apply(
            &self.id,
            Action::Result {
                call: book.expected.order().call,
                content: "归档完成".into(),
                failed: false,
            },
        )?;
        book.receipt = Some(receipt.sequence);
        self.host.0.publish(&mut book)
    }
}
