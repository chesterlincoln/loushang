//! 盘点输入检查失败后，新持有者只做封账。三处私有临时目录退出即清理。
//! 权限、原意图和原库均为合成样本。产品还须持久保存完整关联、执行责任与控制代次。
#[cfg(target_os = "linux")]
mod work_custody_support;

#[cfg(target_os = "linux")]
mod close {
    use crate::work_custody_support::{Result as AppResult, inventory, locations};
    use loushang::harnesswork::{
        attempts::*,
        custody::{Ack, Journal, Key, load, resume::*},
        lifecycle::*,
        rebuild::*,
        *,
    };
    use std::{fs::File, io::Write, os::unix::fs::PermissionsExt, path::Path};

    // 每个成功位置单独保存，禁止覆盖。只有完整匹配才可用作本例的下界。
    fn remember(root: &Path, m: &Mark) -> AppResult<()> {
        let w = &m.work;
        let bytes = serde_json::to_vec(&(
            m.ledger,
            &w.scope.product,
            &w.scope.workspace,
            &w.id,
            m.sequence,
            m.digest,
        ))?;
        let mut f = File::create_new(root.join(m.sequence.to_string()))?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        File::open(root)?.sync_all()?;
        Ok(())
    }
    fn recall(root: &Path, key: &Key, n: u64) -> AppResult<Mark> {
        let bytes = std::fs::read(root.join(n.to_string()))?;
        let (ledger, product, workspace, id, sequence, digest): (
            [u8; 16],
            String,
            String,
            String,
            u64,
            [u8; 32],
        ) = serde_json::from_slice(&bytes)?;
        let work = WorkId {
            scope: Scope { product, workspace },
            id,
        };
        if work != key.work || ledger != key.ledger || sequence != n {
            return Err("独立确认与原工作不符".into());
        }
        Ok(Mark {
            ledger,
            work,
            sequence,
            digest,
        })
    }

    // 固定任务。这里的凭据由合成产品保管，绝不从工作历史推生成原证。
    struct Owner {
        floor: Mark,
    }
    fn source() -> Source {
        Source {
            work: inventory().work,
            origin: inventory().origins[0].clone(),
            position: 8,
            version: "input4".into(),
        }
    }
    fn command(operation: &str, action: Action) -> Command {
        Command {
            operation: operation.into(),
            actor: "manager".into(),
            action,
        }
    }
    impl Owner {
        fn original<T>(&self, value: T) -> Original<T> {
            Original {
                ledger: self.floor.ledger,
                work: inventory().work,
                value,
            }
        }
    }
    impl Reader for Owner {
        fn read(&self, _: &Source) -> Result<Proof, Issue> {
            Err(Issue::Unsupported)
        }
        fn current(&self, _: &WorkId) -> Result<Artifact, Issue> {
            Err(Issue::Unsupported)
        }
    }
    impl Supervisor for Owner {
        fn certify(&self, h: &Receipt, c: &Command) -> Result<Certificate, Issue> {
            if !matches!(c.action, Action::Start | Action::Dispatch(_)) {
                return Err(Issue::Denied);
            }
            Ok(Certificate {
                head: h.clone(),
                command: c.clone(),
                id: "checked".into(),
                decision: Decision::Ready,
            })
        }
    }
    impl ArchiveReader for Owner {
        fn admission(&self, _: &WorkId) -> Result<Original<Admission>, Issue> {
            Ok(self.original(inventory()))
        }
        fn read(&self, s: &Source) -> Result<Original<Observation>, Issue> {
            if s != &source() {
                return Err(Issue::Missing);
            }
            Ok(self.original(Observation {
                source: source(),
                attempt: 2,
                actor: "clerk".into(),
                effect: "count".into(),
                subject: None,
                result: ObservationResult::Failed(Failure::Input),
            }))
        }
        fn current(&self, _: &WorkId) -> Result<Original<Artifact>, Issue> {
            Err(Issue::Unsupported)
        }
    }
    impl Authority for Owner {
        fn anchor(&self, _: &Key) -> Result<Mark, Issue> {
            Ok(self.floor.clone())
        }
        fn authorize(&self, m: &Mark, _: &[Entry], update: Option<&Update>) -> Result<(), Issue> {
            let allowed = match update {
                None => m == &self.floor,
                Some(Update::Report(r)) => {
                    m == &self.floor
                        && r.operation == "record"
                        && r.attempt.sequence() == 2
                        && r.link.sequence() == 4
                }
                Some(Update::Control(c)) => {
                    m.sequence == 5 && *c == command("finish", Action::Close)
                }
                _ => false,
            };
            if allowed { Ok(()) } else { Err(Issue::Denied) }
        }
        fn settled(&self, _: &Key, _: u64) -> Result<Original<Settlement>, Issue> {
            // 执行者独立确认任务已失败并结清。真正的产品按效果键取证。
            let observation = Observation {
                source: source(),
                attempt: 2,
                actor: "clerk".into(),
                effect: "count".into(),
                subject: None,
                result: ObservationResult::Failed(Failure::Input),
            };
            Ok(self.original(Settlement {
                attempt: 2,
                step: "count".into(),
                actor: "clerk".into(),
                effect: "count".into(),
                subject: None,
                dispatch: Some(3),
                cancel: None,
                result: Disposition::Finished(Box::new(observation)),
            }))
        }
        fn certify(&self, h: &Receipt, c: &Command) -> Result<Certificate, Issue> {
            if *c != command("finish", Action::Close) {
                return Err(Issue::Denied);
            }
            Ok(Certificate {
                head: h.clone(),
                command: c.clone(),
                id: "all-settled".into(),
                decision: Decision::Settled,
            })
        }
    }

    fn initial(root: &Path, data: &File, control: &File) -> AppResult<Key> {
        let mut book = Ledger::new(inventory().work.scope)?;
        let key = Key {
            ledger: book.archive_id(),
            work: inventory().work,
        };
        let mut j = Journal::reserve(&mut book, &key, data, control)?;
        let mut save = |book: &Ledger, h: &Receipt| -> AppResult<Mark> {
            let Ack::Stored(m) = j.append(book, h)? else {
                return Err("旧决定不得交接".into());
            };
            remember(root, &m)?;
            Ok(m)
        };
        let first = book.accept(inventory())?;
        let src = Evidence::new(Owner {
            floor: save(&book, &first)?,
        });
        let Change::Applied(start) = book.control(&first, command("start", Action::Start), &src)?
        else {
            return Err("已启用".into());
        };
        save(&book, &start)?;
        let intent = book.attempt(
            &start,
            Attempt {
                operation: "intent".into(),
                step: "count".into(),
                actor: "clerk".into(),
                effect: "count".into(),
                subject: None,
            },
            &src,
        )?;
        save(&book, &intent)?;
        let Change::Applied(sent) = book.control(
            &intent,
            command("send", Action::Dispatch(intent.clone())),
            &src,
        )?
        else {
            return Err("不得重发".into());
        };
        save(&book, &sent)?;
        // 已确认首次派发，假执行者检查输入失败。交接来源后原宿主停止。
        let link = book.link(
            &sent,
            Link {
                operation: "evidence".into(),
                step: "count".into(),
                source: source(),
            },
        )?;
        save(&book, &link)?;
        Ok(key)
    }
    pub fn run() -> AppResult<()> {
        let (_private, data, control) = locations()?;
        let archive = tempfile::Builder::new()
            .permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir()?;
        let root = archive.path();
        let key = initial(root, &data, &control)?;
        let floor = recall(root, &key, 4)?;
        let cold = load(&key, Some(&floor), &data, &control)?;
        let mut w = Writer::open(
            &key,
            &floor,
            cold.mark(),
            &data,
            &control,
            Owner {
                floor: floor.clone(),
            },
        )?;
        let report = Report {
            operation: "record".into(),
            attempt: w.find("intent").ok_or("缺意图")?,
            link: w.find("evidence").ok_or("缺交接")?,
        };
        let recorded = w.append(&floor, Update::Report(report))?;
        remember(root, &recorded)?;
        let end = w.append(&recorded, Update::Control(command("finish", Action::Close)))?;
        remember(root, &end)?;
        drop(w);
        let confirmed = recall(root, &key, 9)?;
        let final_view = load(&key, Some(&confirmed), &data, &control)?;
        let mut closure = final_view.history().iter().skip(6).map(Entry::event);
        if !matches!(closure.next(),Some(Event::StepClosed{step,report:Some(_)} ) if step=="count")
            || !matches!(closure.next(),Some(Event::StepClosed{step,report:None}) if step=="review")
            || !matches!(closure.next(), Some(Event::PlanClosed(Outcome::Failed)))
            || !matches!(closure.next(),Some(Event::Controlled(r)) if r.outcome==Some(Outcome::Failed))
            || closure.next().is_some()
            || final_view.view()?.lifecycle().phase != Phase::Terminal(Outcome::Failed)
        {
            return Err("封账与原失败不符".into());
        }
        println!("已复核盘点失败。原交接 4，报告 5，两步骤、计划和工作终局 6–9，未重新派发。");
        Ok(())
    }
}
#[cfg(target_os = "linux")]
fn main() -> work_custody_support::Result<()> {
    close::run()
}
#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("本示例需 Linux 本机保管。")
}
