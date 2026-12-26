//! 同账本只保留一个写入口，每个在途尝试预留一个结果来源。
use super::Product;
use loushang::harnesswork::{attempts::*, goal, *};
use std::{collections::BTreeMap, ops::Deref};

const LINKS: usize = 16384;
const RESULTS: &str = "result.";
struct Hold {
    intent: Receipt,
    claimed: bool,
}
pub struct Host {
    ledger: Ledger,
    used: usize,
    held: BTreeMap<String, Hold>,
    // 仅模拟原库按分支顺序签发的提交位置。多个工作可共享原分支。
    positions: BTreeMap<Origin, u64>,
}
impl Deref for Host {
    type Target = Ledger;
    fn deref(&self) -> &Ledger {
        &self.ledger
    }
}
impl Host {
    pub(super) fn new(scope: Scope) -> Result<Self, Error> {
        Ok(Self {
            ledger: Ledger::new(scope)?,
            used: 0,
            held: BTreeMap::new(),
            positions: BTreeMap::new(),
        })
    }

    pub(super) fn assign(
        &mut self,
        goal: &mut goal::Goal,
        version: &goal::Version,
        input: goal::Assignment,
    ) -> Result<goal::Disposition, goal::Error> {
        if input.operation.starts_with(RESULTS) {
            return Err(goal::Error::Conflict);
        }
        goal.assign("submit", version, input, &mut self.ledger)
    }

    fn room(&self) -> Result<(), Error> {
        if self.used + self.held.len() >= LINKS {
            Err(Error::Capacity)
        } else {
            Ok(())
        }
    }

    fn admission(&self, work: &WorkId, product: &Product) -> Result<&Admission, Error> {
        let entry = self.history(work)?.first().ok_or(Error::History)?;
        let Event::Accepted(a) = entry.event() else {
            return Err(Error::History);
        };
        if entry.receipt() != &product.admission || a.binding != product.frozen {
            return Err(Error::Foreign);
        }
        Ok(a)
    }

    pub fn attempt(
        &mut self,
        head: &Receipt,
        a: Attempt,
        source: &Evidence<Product>,
    ) -> Result<Receipt, Error> {
        self.admission(head.work(), source.reader())?;
        if a.operation.starts_with(RESULTS) {
            return Err(Error::Conflict);
        }
        if self.find(&a.operation).is_some() {
            return self.ledger.attempt(head, a, source);
        }
        self.room()?;
        let intent = self.ledger.attempt(head, a, source)?;
        self.held.insert(
            intent.work().id.clone(),
            Hold {
                intent: intent.clone(),
                claimed: false,
            },
        );
        Ok(intent)
    }

    // 产品先查授权。取回已有意图不会重复发出启动资格。
    pub fn claim(&mut self, intent: &Receipt) -> Result<(), Error> {
        let slot = self.held.get_mut(&intent.work().id).ok_or(Error::Phase)?;
        if slot.intent != *intent || slot.claimed {
            return Err(Error::Phase);
        }
        slot.claimed = true;
        Ok(())
    }

    fn source(&self, work: &WorkId, origin: &Origin) -> Source {
        let position = self.positions.get(origin).copied().unwrap_or(0) + 1;
        Source {
            work: work.clone(),
            origin: origin.clone(),
            position,
            version: format!("fixed-{position}"),
        }
    }

    fn append(&mut self, head: &Receipt, link: Link) -> Result<Receipt, Error> {
        let source = link.source.clone();
        let receipt = self.ledger.link(head, link)?;
        self.positions.insert(source.origin, source.position);
        self.used += 1;
        Ok(receipt)
    }

    // 普通交接没有传入预留身份的入口。精确重取沿用之前的来源位置。
    pub fn note(&mut self, head: &Receipt, op: &str, step: &str) -> Result<Receipt, Error> {
        if op.starts_with(RESULTS) {
            return Err(Error::Conflict);
        }
        if let Some(saved) = self.find(op) {
            let entry = &self.history(saved.work())?[saved.sequence() as usize];
            let Event::Linked(old) = entry.event() else {
                return Err(Error::Conflict);
            };
            if old.step != step {
                return Err(Error::Conflict);
            }
            return self.ledger.link(head, old.clone());
        }
        self.room()?;
        let Event::Accepted(a) = self.history(head.work())?[0].event() else {
            return Err(Error::History);
        };
        let index = a
            .steps
            .iter()
            .position(|s| s.id == step)
            .ok_or(Error::UnknownStep)?;
        let origin = a.origins.get(index).ok_or(Error::Foreign)?;
        let source = self.source(head.work(), origin);
        self.append(
            head,
            Link {
                operation: op.into(),
                step: step.into(),
                source,
            },
        )
    }

    // 示例只允许此入口消耗一个预留。原调用、步骤、来源和操作号均由宿主解析。
    pub fn link_result(
        &mut self,
        intent: &Receipt,
        finding: Finding,
        records: &Evidence<Product>,
    ) -> Result<Report, Error> {
        let product = records.reader();
        let a = self.admission(intent.work(), product)?;
        if let Some((proof, r)) = product
            .records
            .borrow()
            .iter()
            .find(|(p, _)| p.attempt == *intent)
        {
            return if proof.finding == finding {
                Ok(r.clone())
            } else {
                Err(Error::Conflict)
            };
        }
        let slot = self.held.get(&intent.work().id).ok_or(Error::Phase)?;
        if slot.intent != *intent || !slot.claimed {
            return Err(Error::Phase);
        }
        let history = self.history(intent.work())?;
        let head = history.last().ok_or(Error::History)?.receipt().clone();
        let Event::Attempted(call) = history[intent.sequence() as usize].event() else {
            return Err(Error::Phase);
        };
        let origin = a
            .origins
            .get(usize::from(call.subject.is_some()))
            .ok_or(Error::Foreign)?;
        let source = self.source(intent.work(), origin);
        let proof = product.confirm(source.clone(), intent, call, finding, history)?;
        // 已用数严格递增且不超过全账容量。交接和报告共用编号，后缀区分用途。
        let serial = self.used + 1;
        let link = self.append(
            &head,
            Link {
                operation: format!("{RESULTS}{serial}.link"),
                step: call.step.clone(),
                source,
            },
        )?;
        let report = Report {
            operation: format!("{RESULTS}{serial}.report"),
            attempt: intent.clone(),
            link,
        };
        product.records.borrow_mut().push((proof, report.clone()));
        self.held.remove(&intent.work().id);
        Ok(report)
    }

    pub fn report(
        &mut self,
        head: &Receipt,
        r: Report,
        source: &Evidence<Product>,
    ) -> Result<Receipt, Error> {
        let product = source.reader();
        self.admission(head.work(), product)?;
        if !product
            .records
            .borrow()
            .iter()
            .any(|(_, saved)| *saved == r)
        {
            return Err(Error::Mismatch);
        }
        self.ledger.report(head, r, source)
    }
}
