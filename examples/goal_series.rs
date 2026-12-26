//! 合成财务产品。独占一个新账本，最多两批、每批两次尝试，预留四个交接位置。
//! 用户和两名角色的身份固定。真实装配还须逐次核权、保存原始记录与所有清理凭据。
mod goal_support;
use lifecycle::Action as Work;
use loushang::{
    harnesswork::{
        attempts::*,
        goal::{self, series::*},
        lifecycle::{self, Certificate, Command, Decision, Outcome, Supervisor},
        *,
    },
    method::{Check, Duty, Plan, Support},
};
use std::cell::{Cell, RefCell};
type Any = Box<dyn std::error::Error>;

fn order(acceptance: &str) -> goal::Request {
    goal::Request {
        text: "修正备注导出".into(),
        requirements: vec![goal::Requirement {
            id: "notes".into(),
            text: "单列备注可读回".into(),
            acceptance: acceptance.into(),
        }],
    }
}

struct Original {
    proof: Proof,
    report: Report,
    receipt: Option<Receipt>,
}
struct Finance {
    plans: [Plan; 2],
    frozen: RefCell<Vec<(WorkId, goal::Snapshot)>>,
    entries: RefCell<Vec<Original>>,
    outputs: RefCell<Vec<(WorkId, Artifact, String)>>,
    unavailable: Cell<bool>,
}
impl Finance {
    fn new() -> Result<Self, Any> {
        let first = goal_support::plan()?;
        let mut changed = first.definition().clone();
        changed.revision += 1;
        changed.roles[0].responsibility = "对备注加引号，内部引号成对转义".into();
        let next = first.revise(
            &changed,
            &[
                Support {
                    role: "developer".into(),
                    duty: Duty::Produce,
                    capabilities: vec![],
                    constraints: vec![],
                    checks: vec![],
                },
                Support {
                    role: "reviewer".into(),
                    duty: Duty::Review,
                    capabilities: vec![],
                    constraints: vec!["read-only".into()],
                    checks: vec![Check {
                        criterion: "csv-round-trip".into(),
                        evidence: "test-report".into(),
                    }],
                },
            ],
        )?;
        Ok(Self {
            plans: [first, next],
            frozen: RefCell::default(),
            entries: RefCell::default(),
            outputs: RefCell::default(),
            unavailable: Cell::new(false),
        })
    }
    fn route(&self, s: &Checkpoint, basis: &goal::Version) -> Result<goal::Route, Issue> {
        // 只有原独立复查报告确实拒绝，才采用针对该失败的第二种实现。
        let prior = s.previous.as_ref().and_then(|p| p.feedback.as_ref());
        let index = if let Some(feedback) = prior {
            let entries = self.entries.borrow();
            let original = entries
                .iter()
                .find(|x| x.receipt.as_ref() == Some(feedback))
                .ok_or(Issue::Missing)?;
            if !matches!(
                original.proof.finding,
                Finding::Checked {
                    verdict: Verdict::Rejected,
                    ..
                }
            ) {
                return Err(Issue::Corrupt);
            }
            1
        } else {
            0
        };
        let mut r = goal_support::project(&self.plans[index], basis).map_err(|_| Issue::Corrupt)?;
        r.source = format!("export-{}", r.method_revision);
        r.context = format!("revision-{}-strategy-{index}", s.snapshot.revision);
        Ok(r)
    }
}
impl Policy for Finance {
    fn confirm(&self, s: &Checkpoint, a: &Action) -> Result<Approval, Issue> {
        if s.used >= s.limit {
            return Err(Issue::Denied);
        }
        let prior = s.previous.as_ref();
        match a {
            Action::Edit(goal::Change::Prepare { route, .. })
                if self.route(s, &s.snapshot.version)? == *route => {}
            Action::Resume => {
                self.route(s, &s.snapshot.version)?;
            }
            Action::Assign { input, .. }
                if self.route(s, &input.current.basis)? == input.current
                    && s.snapshot.reviewer.as_deref() == Some("finance") => {}
            _ => return Err(Issue::Denied),
        }
        Ok(Approval {
            basis: s.snapshot.version.clone(),
            id: format!("policy-{}", s.snapshot.version.sequence()),
            action: a.clone(),
            previous: prior.map(|p| p.terminal.clone()),
            feedback: prior.and_then(|p| p.feedback.clone()),
        })
    }
}
impl Reader for Finance {
    fn read(&self, s: &Source) -> Result<Proof, Issue> {
        if self.unavailable.get() {
            return Err(Issue::Busy);
        }
        self.entries
            .borrow()
            .iter()
            .find(|e| e.proof.source == *s)
            .map(|e| e.proof.clone())
            .ok_or(Issue::Missing)
    }
    fn current(&self, w: &WorkId) -> Result<Artifact, Issue> {
        self.outputs
            .borrow()
            .iter()
            .find(|(id, _, _)| id == w)
            .map(|(_, a, _)| a.clone())
            .ok_or(Issue::Missing)
    }
}
impl Supervisor for Finance {
    fn certify(&self, head: &Receipt, c: &Command) -> Result<Certificate, Issue> {
        let specs = self.frozen.borrow();
        let (_, s) = specs
            .iter()
            .find(|(w, _)| w == head.work())
            .ok_or(Issue::Missing)?;
        if c.actor != "lead" || s.reviewer.as_deref() != Some("finance") {
            return Err(Issue::Denied);
        }
        let entries = self.entries.borrow();
        let mut outcomes = entries
            .iter()
            .filter(|x| x.proof.source.work == *head.work());
        let decision = match &c.action {
            Work::Start if head.sequence() == 0 => Decision::Ready,
            Work::Dispatch(_) if outcomes.clone().count() < 2 && entries.len() < 4 => {
                Decision::Ready
            }
            Work::Close => {
                // 本装配两次工作函数均同步返回，没有后台任务。两个报告确认后才能结清。
                if !matches!(
                    outcomes.next().map(|x| &x.proof.finding),
                    Some(Finding::Produced(_))
                ) || !outcomes.next().is_some_and(|x| {
                    x.receipt.is_some() && matches!(x.proof.finding, Finding::Checked { .. })
                }) {
                    return Err(Issue::Unconfirmed);
                }
                Decision::Settled
            }
            _ => return Err(Issue::Unconfirmed),
        };
        Ok(Certificate {
            head: head.clone(),
            command: c.clone(),
            id: format!("actual-{}", c.operation),
            decision,
        })
    }
}

struct Host {
    series: Series,
    ledger: Ledger,
    source: Evidence<Finance>,
    head: Option<Receipt>,
}
impl Host {
    fn new() -> Result<Self, Any> {
        let ledger = Ledger::new(Scope {
            product: "export".into(),
            workspace: "finance".into(),
        })?;
        let source = Evidence::new(Finance::new()?);
        let series = Series::new("csv", order("a,b 必须仍是一个字段"), 2, &ledger, &source)?;
        Ok(Self {
            series,
            ledger,
            source,
            head: None,
        })
    }
    fn change(&mut self, a: Action) -> Result<(), Any> {
        let basis = self.series.current().snapshot.version.clone();
        self.series.apply(
            &format!("cmd-{}", basis.sequence()),
            &basis,
            a,
            &mut self.ledger,
            &self.source,
        )?;
        Ok(())
    }
    fn plan(&mut self) -> Result<(), Any> {
        let s = self.series.current();
        let n = s.used + 1;
        let route = self
            .source
            .reader()
            .route(s, &s.snapshot.version)
            .map_err(|_| "缺规划依据")?;
        self.change(Action::Edit(goal::Change::Prepare {
            route: route.clone(),
            reason: "按现行要求检查备注列".into(),
        }))?;
        println!(
            "第 {n} 批，方法修订 {}，{}",
            route.method_revision, route.tasks[0].action
        );
        // 模拟财务负责人查看完整新计划后确认。
        self.change(Action::Edit(goal::Change::Confirm {
            current: route.clone(),
            reviewer: "finance".into(),
        }))?;
        let work = WorkId {
            scope: Scope {
                product: "export".into(),
                workspace: "finance".into(),
            },
            id: format!("run-{n}"),
        };
        self.source
            .reader()
            .frozen
            .borrow_mut()
            .push((work.clone(), self.series.current().snapshot.clone()));
        let key = format!("cmd-{}", self.series.current().snapshot.version.sequence());
        self.head = None;
        self.change(Action::Assign {
            input: Box::new(goal::Assignment {
                current: route,
                work,
                operation: format!("accept-{n}"),
                batch: format!("batch-{n}"),
                binding: format!("frozen-{n}"),
            }),
            start: Command {
                operation: format!("start-{n}"),
                actor: "lead".into(),
                action: Work::Start,
            },
        })?;
        // 使用原命令查决定。已登记不能直接当作可以执行，实际控制前仍须核实当前状态。
        let saved = self.series.find(&key).ok_or("原受理决定待核实")?;
        match (&saved.snapshot.outcome, &saved.pending) {
            (Some(goal::Disposition::Refused(_)), None) => {
                Err("工作账本拒绝，额度已扣，需重新准备".into())
            }
            (Some(goal::Disposition::Admitted(admission)), Some(p))
                if admission == &p.admission =>
            {
                let Some(started) = &p.started else {
                    return Err("启用尚未确认，保持隔离并核对原工作".into());
                };
                if saved.snapshot.version != self.series.current().snapshot.version
                    || self
                        .ledger
                        .history(admission.work())?
                        .last()
                        .map(Entry::receipt)
                        != Some(started)
                {
                    return Err("工作已前进，禁止重做".into());
                }
                self.head = Some(started.clone());
                Ok(())
            }
            _ => Err("原受理决定待核实".into()),
        }
    }
    fn head(&self) -> Result<Receipt, Any> {
        self.head.clone().ok_or_else(|| "尚未启用".into())
    }
    fn control(&mut self, action: Work) -> Result<(), Any> {
        let h = self.head()?;
        let c = Command {
            operation: format!("work-{}-{}", h.work().id, h.sequence()),
            action,
            actor: "lead".into(),
        };
        let lifecycle::Change::Applied(r) = self.ledger.control(&h, c, &self.source)? else {
            return Err("禁止重复驱动".into());
        };
        self.head = Some(r);
        Ok(())
    }
    fn run_step(&mut self, subject: Option<Receipt>) -> Result<(), Any> {
        let h = self.head()?;
        let n = self.series.current().used;
        let step = usize::from(subject.is_some());
        let key = format!("{n}-{step}");
        let call = Attempt {
            operation: format!("attempt-{key}"),
            actor: ["developer", "auditor"][step].into(),
            step: ["implement", "verify"][step].into(),
            effect: format!("effect-{key}"),
            subject,
        };
        let intent = self.ledger.attempt(&h, call.clone(), &self.source)?;
        self.head = Some(intent.clone());
        self.control(Work::Dispatch(intent.clone()))?;
        let records = self.source.reader();
        let history = self.ledger.history(h.work())?;
        let view = View::replay(&self.head()?, history)?;
        let admission = view.admission();
        let finding = if step == 0 {
            let method = admission.method_revision;
            let input = if admission.revision == 1 {
                "a,b"
            } else {
                "a,\"b\""
            };
            let csv = match method {
                3 => format!("{input}\n"),
                4 => format!("\"{}\"\n", input.replace('"', "\"\"")),
                _ => return Err("未支持方法".into()),
            };
            let artifact = Artifact {
                id: "patch".into(),
                version: format!("v{n}"),
            };
            records
                .outputs
                .borrow_mut()
                .push((h.work().clone(), artifact.clone(), csv));
            Finding::Produced(artifact)
        } else {
            let outputs = records.outputs.borrow();
            let (_, a, csv) = outputs
                .iter()
                .find(|(w, _, _)| w == h.work())
                .ok_or("无法定位产物")?;
            let expected = if admission.revision == 1 {
                "\"a,b\"\n"
            } else {
                "\"a,\"\"b\"\"\"\n"
            };
            Finding::Checked {
                artifact: a.clone(),
                verdict: if csv == expected {
                    Verdict::Passed
                } else {
                    Verdict::Rejected
                },
            }
        };
        let source = Source {
            work: h.work().clone(),
            origin: admission.origins[step].clone(),
            position: n as u64,
            version: format!("source-{key}"),
        };
        let link = self.ledger.link(
            &self.head()?,
            Link {
                operation: format!("link-{key}"),
                step: call.step,
                source: source.clone(),
            },
        )?;
        self.head = Some(link.clone());
        records.entries.borrow_mut().push(Original {
            proof: Proof {
                source,
                attempt: intent.clone(),
                actor: call.actor,
                effect: call.effect,
                subject: call.subject,
                finding,
            },
            report: Report {
                operation: format!("report-{key}"),
                attempt: intent,
                link,
            },
            receipt: None,
        });
        Ok(())
    }
    fn submit(&mut self) -> Result<Receipt, Error> {
        let records = self.source.reader();
        let report = records
            .entries
            .borrow()
            .last()
            .ok_or(Error::Phase)?
            .report
            .clone();
        let receipt = self
            .ledger
            .report(&report.link, report.clone(), &self.source)?;
        records
            .entries
            .borrow_mut()
            .last_mut()
            .ok_or(Error::Phase)?
            .receipt = Some(receipt.clone());
        self.head = Some(receipt.clone());
        Ok(receipt)
    }
    // 封账后单独登记，不在重试 Record 时再次 Close。重取返回的版本只用于读取历史。
    fn record(&mut self, basis: &goal::Version, end: &Receipt) -> Result<Outcome, Any> {
        let key = format!("cmd-{}", basis.sequence());
        self.series.apply(
            &key,
            basis,
            Action::Record(end.clone()),
            &mut self.ledger,
            &self.source,
        )?;
        Ok(self
            .series
            .find(&key)
            .and_then(|s| s.previous.as_ref())
            .ok_or("原终局尚未核实")?
            .outcome)
    }
}

fn main() -> Result<(), Any> {
    let mut host = Host::new()?;
    host.plan()?;
    host.run_step(None)?;
    let produced = host.submit()?;
    host.run_step(Some(produced))?;
    host.change(Action::Pause)?;
    host.change(Action::Edit(goal::Change::Revise {
        request: order("逗号保留，内部引号须双写"),
        reason: "增加备注中的引号".into(),
    }))?;
    host.source.reader().unavailable.set(true);
    assert_eq!(host.submit(), Err(Error::Evidence(Issue::Busy)));
    let link = host.head()?;
    let view = View::replay(&link, host.ledger.history(link.work())?)?;
    assert!(matches!(view.progress(), Progress::Pending(_)));
    println!(
        "目标已暂停，工作 {:?}，检查未决，原库忙。保留原交接和操作号",
        view.lifecycle().phase
    );
    host.source.reader().unavailable.set(false);
    host.submit()?;
    host.control(Work::Close)?;
    let terminal = host.head()?;
    let basis = host.series.current().snapshot.version.clone();
    host.source.reader().unavailable.set(true);
    let Err(missing) = host.record(&basis, &terminal) else {
        return Err("缺少原始材料时不应确认终局".into());
    };
    assert_eq!(
        missing.downcast_ref::<goal::Error>(),
        Some(&goal::Error::Work(Error::Evidence(Issue::Busy)))
    );
    assert!(host.series.current().pending.is_some());
    println!("工作已封账，原库忙，目标暂未登记。保留终局回执，仅重试 Record");
    host.source.reader().unavailable.set(false);
    assert_eq!(host.record(&basis, &terminal)?, Outcome::Failed);
    assert_eq!(
        host.ledger
            .history(terminal.work())?
            .last()
            .map(Entry::receipt),
        Some(&terminal)
    );
    println!("旧版检查拒绝，原工作已结清，未自动推进");
    host.change(Action::Resume)?;
    host.plan()?;
    host.run_step(None)?;
    let produced = host.submit()?;
    host.run_step(Some(produced))?;
    host.submit()?;
    host.control(Work::Close)?;
    let basis = host.series.current().snapshot.version.clone();
    assert_eq!(host.record(&basis, &host.head()?)?, Outcome::Completed);
    assert_eq!(host.source.reader().entries.borrow().len(), 4);
    let s = host.series.current();
    println!(
        "第 2 批独立检查通过，已用 {}/{} 批、{}/128 次变更。批次额度耗尽，目标交付仍待确认",
        s.used,
        s.limit,
        s.snapshot.version.sequence()
    );
    Ok(())
}
