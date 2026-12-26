use crate::work_custody_support::{Result, inventory};
use loushang::harnesswork::{
    attempts::*,
    custody::{Ack, Journal},
    lifecycle::*,
    rebuild::Mark,
    *,
};

// 代替此合成任务已核实的产品决定，未连接执行器或外部库。
#[derive(Default)]
pub struct Sample {
    pub results: std::cell::OnceCell<Proof>,
}
impl Reader for Sample {
    fn read(&self, s: &Source) -> std::result::Result<Proof, Issue> {
        self.results
            .get()
            .filter(|p| &p.source == s)
            .cloned()
            .ok_or(Issue::Missing)
    }
    fn current(&self, _: &WorkId) -> std::result::Result<Artifact, Issue> {
        Err(Issue::Missing)
    }
}
impl Supervisor for Sample {
    fn certify(&self, h: &Receipt, c: &Command) -> std::result::Result<Certificate, Issue> {
        if h.work() != &inventory().work
            || c.actor != "manager"
            || !matches!(c.action, Action::Start | Action::Dispatch(_))
        {
            return Err(Issue::Denied);
        }
        Ok(Certificate {
            head: h.clone(),
            command: c.clone(),
            id: c.operation.clone(),
            decision: Decision::Ready,
        })
    }
}
pub fn control(
    book: &mut Ledger,
    h: &Receipt,
    op: &str,
    action: Action,
    src: &Evidence<Sample>,
) -> Result<Receipt> {
    let command = Command {
        operation: op.into(),
        actor: "manager".into(),
        action,
    };
    let Change::Applied(next) = book.control(h, command, src)? else {
        return Err("旧命令不得再派发".into());
    };
    Ok(next)
}
pub fn persist(j: &mut Journal, b: &Ledger, h: &Receipt) -> Result<Mark> {
    let Ack::Stored(m) = j.append(b, h)? else {
        return Err("重取不得再派发".into());
    };
    Ok(m)
}

pub fn dispatch(
    book: &mut Ledger,
    j: &mut Journal,
    source: &Evidence<Sample>,
) -> Result<(Receipt, Receipt, Mark)> {
    let plan = inventory();
    let first = book.accept(plan)?;
    persist(j, book, &first)?;
    let start = control(book, &first, "start", Action::Start, source)?;
    persist(j, book, &start)?;
    let count = book.attempt(
        &start,
        Attempt {
            operation: "count-item".into(),
            step: "count".into(),
            actor: "checker".into(),
            effect: "shelf-count".into(),
            subject: None,
        },
        source,
    )?;
    persist(j, book, &count)?;
    let sent = control(
        book,
        &count,
        "dispatch",
        Action::Dispatch(count.clone()),
        source,
    )?;
    let last = persist(j, book, &sent)?;
    Ok((count, sent, last))
}
