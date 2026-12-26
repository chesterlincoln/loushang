//! 私有临时目录、单工作宿主、独立合成执行记录和来源。生产场景应持久保存关联。
#[path = "work_custody_support/dispatch.rs"]
mod dispatch;
mod work_custody_support;
use loushang::harnesswork::{
    Error as Work,
    attempts::*,
    custody::{Journal, Key, load, resume::*},
    lifecycle::*,
    rebuild::*,
    *,
};
use work_custody_support::{inventory, locations};

struct Inventory {
    key: Key,
    checked: Option<Observation>,
    source: std::rc::Rc<std::cell::RefCell<Observation>>,
    floor: Mark,
}
impl Inventory {
    fn original<T>(&self, value: T) -> Original<T> {
        Original {
            ledger: self.key.ledger,
            work: self.key.work.clone(),
            value,
        }
    }
}
impl ArchiveReader for Inventory {
    fn admission(&self, _: &WorkId) -> Result<Original<Admission>, Issue> {
        Ok(self.original(inventory()))
    }
    fn read(&self, s: &Source) -> Result<Original<Observation>, Issue> {
        if s != &self.source.borrow().source {
            return Err(Issue::Missing);
        }
        Ok(self.original(self.source.borrow().clone()))
    }
    fn current(&self, _: &WorkId) -> Result<Original<Artifact>, Issue> {
        Err(Issue::Unsupported)
    }
}
impl Authority for Inventory {
    fn anchor(&self, _: &Key) -> Result<Mark, Issue> {
        Ok(self.floor.clone())
    }
    fn authorize(&self, m: &Mark, _: &[Entry], u: Option<&Update>) -> Result<(), Issue> {
        // 这里仅允许原工作在独占测试环境中补登已核实的那一次失败。
        if m.work != self.key.work || m.ledger != self.key.ledger {
            return Err(Issue::Denied);
        }
        match (m.sequence, u) {
            (3, None) => Ok(()),
            (3, Some(Update::Link(l)))
                if l.source == self.source.borrow().source
                    && l.step == "count"
                    && l.operation == "evidence" =>
            {
                Ok(())
            }
            (4, Some(Update::Report(r)))
                if r.operation == "failure"
                    && r.attempt.sequence() == 2
                    && r.link.sequence() == 4 =>
            {
                Ok(())
            }
            _ => Err(Issue::Denied),
        }
    }
    fn settled(&self, _: &Key, _: u64) -> Result<Original<Settlement>, Issue> {
        let result = self.checked.clone().ok_or(Issue::Unconfirmed)?;
        Ok(self.original(Settlement {
            attempt: 2,
            step: "count".into(),
            actor: "checker".into(),
            effect: "shelf-count".into(),
            subject: None,
            dispatch: Some(3),
            cancel: None,
            result: Disposition::Finished(Box::new(result)),
        }))
    }
    fn certify(&self, _: &Receipt, _: &Command) -> Result<Certificate, Issue> {
        Err(Issue::Denied)
    }
}
fn main() -> work_custody_support::Result<()> {
    let (_root, data, index) = locations()?;
    let plan = inventory();
    let mut book = Ledger::new(plan.work.scope.clone())?;
    let key = Key {
        ledger: book.archive_id(),
        work: plan.work.clone(),
    };
    let mut journal = Journal::reserve(&mut book, &key, &data, &index)?;
    let (_, _, floor) = dispatch::dispatch(
        &mut book,
        &mut journal,
        &Evidence::new(dispatch::Sample::default()),
    )?;
    // 已有当次执行权限且首次派发确认，执行者发现非法输入。报告回执尚未登记。
    let source = Source {
        work: key.work.clone(),
        origin: plan.origins[0].clone(),
        position: 9,
        version: "stock7".into(),
    };
    let record = Observation {
        source: source.clone(),
        attempt: 2,
        actor: "checker".into(),
        effect: "shelf-count".into(),
        subject: None,
        result: ObservationResult::Failed(Failure::Input),
    };
    // 假原库先返回与执行者不同的错误种类。独立构造，不使用执行方报告生成原证。
    let snapshot = |cause| Observation {
        source: Source {
            work: inventory().work,
            origin: inventory().origins[0].clone(),
            position: 9,
            version: "stock7".into(),
        },
        attempt: 2,
        actor: "checker".into(),
        effect: "shelf-count".into(),
        subject: None,
        result: ObservationResult::Failed(cause),
    };
    let library = std::rc::Rc::new(std::cell::RefCell::new(snapshot(Failure::Execution)));
    drop(journal);
    drop(book);
    let cold = load(&key, Some(&floor), &data, &index)?;
    let open = |checked| {
        Writer::open(
            &key,
            &floor,
            cold.mark(),
            &data,
            &index,
            Inventory {
                key: key.clone(),
                checked,
                floor: floor.clone(),
                source: library.clone(),
            },
        )
    };
    match open(None) {
        Err(loushang::harnesswork::custody::resume::Error::Work(Work::Evidence(
            Issue::Unconfirmed,
        ))) => println!("盘点执行者暂时失联。保留原派发，禁止重发。"),
        Err(e) => return Err(e.into()),
        Ok(_) => return Err("缺少执行方确认".into()),
    }
    // 模拟原执行方恢复联系，确认本次已结清。产品再次检查控制权。
    let mut writer = open(Some(record))?;
    let mark = writer.append(
        cold.mark(),
        Update::Link(Link {
            operation: "evidence".into(),
            step: "count".into(),
            source,
        }),
    )?;
    let report = Report {
        operation: "failure".into(),
        attempt: writer.find("count-item").ok_or("意图缺失")?,
        link: writer.find("evidence").ok_or("来源缺失")?,
    };
    let rejected = writer.append(&mark, Update::Report(report.clone()));
    if !matches!(
        rejected,
        Err(loushang::harnesswork::custody::resume::Error::Work(
            Work::Evidence(Issue::Corrupt)
        ))
    ) || writer.mark() != &mark
        || writer.find("failure").is_some()
    {
        return Err("原证冲突没有阻止登记".into());
    }
    println!("原库读数冲突，报告未登记。保留原意图与交接，停止后续执行。");
    // 模拟管理员独立复核原始提交并修复读取快照，原始材料未改。再次核权，复用原交接。
    library.replace(snapshot(Failure::Input));
    let end = writer.append(&mark, Update::Report(report))?;
    drop(writer);
    let after = load(&key, Some(&end), &data, &index)?;
    if !matches!(
        after.view()?.progress(),
        Progress::Observed(_, Finding::Failed(Failure::Input))
    ) {
        return Err("结果未获确认".into());
    }
    println!("原始记录与执行方一致。输入错误已登记，工作尚未封账。");
    Ok(())
}
