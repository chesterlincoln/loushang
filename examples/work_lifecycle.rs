//! 合成订单导出。两个独立的工作区各一份受理，独占账本，每份最多两次来源交接。
//! 本例固定两名操作者，输入、权限及方法不变。真实装配每次须按原库、身份与余量核实。
mod goal_support;
use loushang::{
    harnesswork::{attempts::*, goal, lifecycle::*, *},
    method::Plan,
};
use std::{cell::RefCell, sync::mpsc, thread};
type AnyError = Box<dyn std::error::Error>;

struct Product {
    admitted: Receipt,
    confirmed: goal::Snapshot,
    method: Plan,
    proofs: RefCell<Vec<Proof>>,
    output: RefCell<Option<(Artifact, String)>>,
    active: RefCell<Option<Receipt>>,
    cancelled: RefCell<Option<Receipt>>,
}
impl Reader for Product {
    fn read(&self, s: &Source) -> Result<Proof, Issue> {
        if &s.work != self.admitted.work() {
            return Err(Issue::Denied);
        }
        self.proofs
            .borrow()
            .iter()
            .find(|p| &p.source == s)
            .cloned()
            .ok_or(Issue::Missing)
    }
    fn current(&self, w: &WorkId) -> Result<Artifact, Issue> {
        if w != self.admitted.work() {
            return Err(Issue::Denied);
        }
        self.output
            .borrow()
            .as_ref()
            .map(|(a, _)| a.clone())
            .ok_or(Issue::Missing)
    }
}
impl Supervisor for Product {
    fn certify(&self, head: &Receipt, c: &Command) -> Result<Certificate, Issue> {
        if head.work() != self.admitted.work()
            || c.actor != "lead"
            || self.confirmed.reviewer.as_deref() != Some("finance")
            || self.confirmed.request.requirements.len() != 1
            || self.method.definition().revision != 3
        {
            return Err(Issue::Denied);
        }
        let records = self.proofs.borrow();
        let decision = match &c.action {
            Action::Start if head == &self.admitted => Decision::Ready,
            Action::Dispatch(intent)
                if self.active.borrow().as_ref() == Some(intent) && records.len() < 2 =>
            {
                Decision::Ready
            }
            Action::Resume if records.len() < 2 => Decision::Ready,
            Action::Close if self.active.borrow().is_none() => {
                match records.last().map(|p| &p.finding) {
                    Some(Finding::Stopped { cancel, .. })
                        if self.cancelled.borrow().as_ref() == Some(cancel) =>
                    {
                        Decision::CancelSettled
                    }
                    Some(Finding::Checked { .. }) if records.len() == 2 => Decision::Settled,
                    _ => return Err(Issue::Unconfirmed),
                }
            }
            _ => return Err(Issue::Unconfirmed),
        };
        Ok(Certificate {
            head: head.clone(),
            command: c.clone(),
            id: format!("approval-{}", head.sequence()),
            decision,
        })
    }
}
struct Owner {
    ledger: Ledger,
    head: Receipt,
    source: Evidence<Product>,
}
impl Owner {
    fn open(workspace: &str) -> Result<Self, AnyError> {
        let scope = Scope {
            product: "orders".into(),
            workspace: workspace.into(),
        };
        let mut ledger = Ledger::new(scope.clone())?;
        let mut goal = goal::Goal::new(
            scope.clone(),
            "export",
            goal::Request {
                text: "修正单列 CSV 备注导出".into(),
                requirements: vec![goal::Requirement {
                    id: "escape".into(),
                    text: "备注须保留逗号".into(),
                    acceptance: "将 a,b 导成带双引号的单列记录，末尾换行".into(),
                }],
            },
        )?;
        let method = goal_support::plan()?;
        let basis = goal.current().version.clone();
        let route = goal_support::project(&method, &basis)?;
        let proposed = goal.edit(
            "prepare",
            &basis,
            goal::Change::Prepare {
                route: route.clone(),
                reason: "复现错列".into(),
            },
        )?;
        // 合成产品在展示完整计划后取得用户确认。
        let approved = goal.edit(
            "confirm",
            &proposed,
            goal::Change::Confirm {
                current: route.clone(),
                reviewer: "finance".into(),
            },
        )?;
        let confirmed = goal.current().clone();
        let goal::Disposition::Admitted(head) = goal.assign(
            "assign",
            &approved,
            goal::Assignment {
                current: route,
                work: WorkId {
                    scope,
                    id: "work".into(),
                },
                operation: "admit".into(),
                batch: "first".into(),
                binding: "order-v1".into(),
            },
            &mut ledger,
        )?
        else {
            return Err("未受理".into());
        };
        let view = View::replay(&head, ledger.history(head.work())?)?;
        let a = view.admission();
        if a.binding != "order-v1"
            || a.revision != confirmed.revision
            || a.method != method.definition().id
            || a.method_revision != method.definition().revision
            || !a
                .steps
                .iter()
                .map(|s| s.id.as_str())
                .eq(["implement", "verify"])
        {
            return Err("绑定不符".into());
        }
        let source = Evidence::new(Product {
            admitted: head.clone(),
            confirmed,
            method,
            proofs: RefCell::default(),
            active: RefCell::default(),
            output: RefCell::default(),
            cancelled: RefCell::default(),
        });
        let mut owner = Self {
            ledger,
            head,
            source,
        };
        owner.apply(Action::Start)?;
        Ok(owner)
    }
    fn view(&self) -> Result<View<'_>, Error> {
        View::replay(&self.head, self.ledger.history(self.head.work())?)
    }
    fn apply(&mut self, action: Action) -> Result<Receipt, AnyError> {
        let cmd = Command {
            operation: format!("ctrl-{}", self.head.sequence()),
            actor: "lead".into(),
            action,
        };
        let Change::Applied(receipt) = self.ledger.control(&self.head, cmd, &self.source)? else {
            return Err("已交接，禁止重发".into());
        };
        self.head = receipt.clone();
        Ok(receipt)
    }
    fn prepare(&mut self, subject: Option<Receipt>) -> Result<Receipt, AnyError> {
        let i = usize::from(subject.is_some());
        let product = self.source.reader();
        // 独占此账本，已在分配时保留两条来源，只有 finish 可以使用。
        if product.active.borrow().is_some() || product.proofs.borrow().len() != i {
            return Err("余量不足或仍未决".into());
        }
        let attempt = Attempt {
            operation: format!("intent-{i}"),
            actor: ["author", "auditor"][i].into(),
            step: ["implement", "verify"][i].into(),
            effect: format!("effect-{i}"),
            subject,
        };
        self.head = self.ledger.attempt(&self.head, attempt, &self.source)?;
        product.active.replace(Some(self.head.clone()));
        Ok(self.head.clone())
    }
    // 仅接收本宿主已核实的同步返回值或 join 结果。真实产品还需把原始凭据写入原库。
    fn finish(&mut self, finding: Finding) -> Result<Receipt, AnyError> {
        let p = self.source.reader();
        let intent = p.active.borrow().clone().ok_or("无未决")?;
        let Event::Attempted(a) =
            self.ledger.history(intent.work())?[intent.sequence() as usize].event()
        else {
            return Err("无尝试".into());
        };
        let i = usize::from(a.subject.is_some());
        let source = Source {
            work: intent.work().clone(),
            origin: self.view()?.admission().origins[i].clone(),
            position: 1,
            version: "entry-1".into(),
        };
        let proof = Proof {
            source: source.clone(),
            actor: a.actor.clone(),
            attempt: intent.clone(),
            subject: a.subject.clone(),
            effect: a.effect.clone(),
            finding,
        };
        let link = Link {
            operation: format!("link-{i}"),
            step: a.step.clone(),
            source,
        };
        p.proofs.borrow_mut().push(proof);
        self.head = self.ledger.link(&self.head, link)?;
        self.head = self.ledger.report(
            &self.head,
            Report {
                operation: format!("report-{i}"),
                attempt: intent,
                link: self.head.clone(),
            },
            &self.source,
        )?;
        p.active.replace(None);
        Ok(self.head.clone())
    }
    fn close(mut self) -> Result<Outcome, AnyError> {
        self.apply(Action::Close)?;
        let Phase::Terminal(outcome) = self.view()?.lifecycle().phase else {
            return Err("未封账".into());
        };
        Ok(outcome)
    }
}

fn export() -> Result<Outcome, AnyError> {
    let mut owner = Owner::open("east")?;
    owner.apply(Action::Pause)?;
    assert!(
        matches!(owner.prepare(None), Err(e) if e.downcast_ref::<Error>() == Some(&Error::Phase))
    );
    println!("暂停中，登记意图受阻");
    owner.apply(Action::Resume)?;
    let intent = owner.prepare(None)?;
    owner.apply(Action::Pause)?;
    assert!(
        matches!(owner.apply(Action::Dispatch(intent.clone())),Err(e) if e.downcast_ref::<Error>()==Some(&Error::Phase))
    );
    println!("暂停中，派发受阻");
    owner.apply(Action::Resume)?;
    owner.apply(Action::Dispatch(intent))?;
    let csv = format!("\"{}\"\n", "a,b".replace('"', "\"\""));
    let version = Artifact {
        id: "patch".into(),
        version: "v1".into(),
    };
    owner
        .source
        .reader()
        .output
        .replace(Some((version.clone(), csv)));
    let report = owner.finish(Finding::Produced(version))?;
    let review = owner.prepare(Some(report))?;
    owner.apply(Action::Dispatch(review))?;
    let (artifact, text) = owner
        .source
        .reader()
        .output
        .borrow()
        .clone()
        .ok_or("缺少产物")?;
    let verdict = if text == "\"a,b\"\n" {
        Verdict::Passed
    } else {
        Verdict::Rejected
    };
    owner.finish(Finding::Checked { artifact, verdict })?;
    owner.close()
}

fn interrupt() -> Result<Outcome, AnyError> {
    let mut owner = Owner::open("west")?;
    let intent = owner.prepare(None)?;
    owner.apply(Action::Dispatch(intent))?;
    thread::scope(|scope| -> Result<(), AnyError> {
        let (tx, rx) = mpsc::channel::<Receipt>();
        let (ready, waiting) = mpsc::channel();
        let job = scope.spawn(move || {
            // 已开始准备第一行，在写出前等待协作信号。通道断开保留未知。
            let mut draft = String::from("a,b");
            ready.send(()).ok()?;
            let request = rx.recv().ok()?;
            draft.clear();
            Some(request)
        });
        waiting.recv()?;
        let request = owner.apply(Action::Cancel)?;
        tx.send(request.clone())?;
        assert!(
            matches!(owner.apply(Action::Close),Err(e) if e.downcast_ref::<Error>()==Some(&Error::Phase))
        );
        println!("已请求取消，未核实收尾前仍为 Cancelling");
        let joined = job
            .join()
            .map_err(|_| "执行结果未知")?
            .ok_or("未核实取消")?;
        if joined != request {
            return Err("取消不匹配".into());
        }
        owner.source.reader().cancelled.replace(Some(joined));
        owner.finish(Finding::Stopped {
            cancel: request,
            dispatched: true,
        })?;
        Ok(())
    })?;
    owner.close()
}

fn main() -> Result<(), AnyError> {
    let result = export()?;
    println!("独立核验后封账 {result:?}");
    assert_eq!(result, Outcome::Completed);
    let end = interrupt()?;
    println!("原执行者已确认并回收 {end:?}");
    assert_eq!(end, Outcome::Cancelled);
    Ok(())
}
