//! 合成产品。每个记录对应一次已核准、已收尾的调用，来源由此产品在内存保留。
//! 实际系统须由原执行者和证据库核实身份、版本和所有检查，不能信任模型返回的结果字段。
mod host;
use crate::goal_support;
pub use host::Host;
use loushang::{
    harnesswork::{attempts::*, goal, *},
    method::Plan,
};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
};
pub type AnyError = Box<dyn std::error::Error>;
pub struct Product {
    binding: BTreeMap<String, (goal::Snapshot, Plan)>,
    frozen: String,
    pub versions: RefCell<BTreeMap<String, String>>,
    admission: Receipt,
    records: RefCell<Vec<(Proof, Report)>>,
    pub awaiting_confirmation: Cell<bool>,
    pub output: RefCell<Option<Artifact>>,
}
impl Product {
    // 本例只有一个单产物方法。生产适配器应按实际绑定核实全部门槛和受测环境。
    pub fn sample(&self, artifact: &Artifact) -> Result<String, Issue> {
        let (_, plan) = self.binding.get(&self.frozen).ok_or(Issue::Corrupt)?;
        let output = plan.stages().next().ok_or(Issue::Corrupt)?;
        if output.outputs.as_slice() != std::slice::from_ref(&artifact.id) {
            return Err(Issue::Corrupt);
        }
        self.versions
            .borrow()
            .get(&artifact.version)
            .cloned()
            .ok_or(Issue::Missing)
    }
    fn confirm(
        &self,
        source: Source,
        intent: &Receipt,
        call: &Attempt,
        finding: Finding,
        history: &[Entry],
    ) -> Result<Proof, Error> {
        if self.awaiting_confirmation.get() {
            return Err(Error::Evidence(Issue::Unconfirmed));
        }
        match (&call.subject, &finding) {
            (None, Finding::Produced(artifact)) => {
                self.sample(artifact).map_err(Error::Evidence)?;
            }
            (Some(subject), Finding::Checked { artifact, .. }) => {
                let entry = history
                    .get(subject.sequence() as usize)
                    .filter(|e| e.receipt() == subject)
                    .ok_or(Error::Mismatch)?;
                let Event::Reported(_, Finding::Produced(original)) = entry.event() else {
                    return Err(Error::Mismatch);
                };
                if artifact != original {
                    return Err(Error::Mismatch);
                }
                self.sample(artifact).map_err(Error::Evidence)?;
            }
            (_, Finding::Failed(_)) => {}
            _ => return Err(Error::Mismatch),
        }
        Ok(Proof {
            source,
            attempt: intent.clone(),
            actor: call.actor.clone(),
            effect: call.effect.clone(),
            subject: call.subject.clone(),
            finding,
        })
    }
}
impl Reader for Product {
    fn read(&self, s: &Source) -> Result<Proof, Issue> {
        if &s.work != self.admission.work() {
            return Err(Issue::Denied);
        }
        if self.awaiting_confirmation.get() {
            return Err(Issue::Unconfirmed);
        }
        let proof = self
            .records
            .borrow()
            .iter()
            .map(|(p, _)| p)
            .find(|p| p.source == *s)
            .cloned()
            .ok_or(Issue::Missing)?;
        if let Finding::Produced(a) | Finding::Checked { artifact: a, .. } = &proof.finding {
            self.sample(a)?;
        }
        Ok(proof)
    }
    fn current(&self, work: &WorkId) -> Result<Artifact, Issue> {
        if work != self.admission.work() {
            return Err(Issue::Denied);
        }
        let artifact = self.output.borrow().clone().ok_or(Issue::Missing)?;
        self.sample(&artifact)?;
        Ok(artifact)
    }
}

pub fn admitted() -> Result<(Host, Receipt, Evidence<Product>), AnyError> {
    let scope = Scope {
        product: "commerce".into(),
        workspace: "order-service".into(),
    };
    let mut host = Host::new(scope.clone())?;
    let (head, product) = add_work(&mut host, scope, 1)?;
    Ok((host, head, product))
}

fn add_work(
    host: &mut Host,
    scope: Scope,
    n: u32,
) -> Result<(Receipt, Evidence<Product>), AnyError> {
    let mut goal = goal::Goal::new(
        scope.clone(),
        &format!("csv-{n}"),
        goal::Request {
            text: "修正单列 CSV 备注导出".into(),
            requirements: vec![goal::Requirement {
                id: "escape".into(),
                text: "备注中保留逗号".into(),
                acceptance: "将 a,b 导成带双引号的单列记录，末尾换行".into(),
            }],
        },
    )?;
    let plan = goal_support::plan()?;
    let basis = goal.current().version.clone();
    let route = goal_support::project(&plan, &basis)?;
    let proposed = goal.edit(
        "suggest",
        &basis,
        goal::Change::Prepare {
            route: route.clone(),
            reason: "先复现备注错列".into(),
        },
    )?;
    // 模拟产品已向用户展示完整条件并取得本版确认。
    let approved = goal.edit(
        "agree",
        &proposed,
        goal::Change::Confirm {
            current: route.clone(),
            reviewer: "finance".into(),
        },
    )?;
    let work = WorkId {
        scope: scope.clone(),
        id: format!("csv-repair-{n}"),
    };
    let frozen = format!("snapshot-{n}");
    let binding = BTreeMap::from([(frozen.clone(), (goal.current().clone(), plan))]);
    let goal::Disposition::Admitted(head) = host.assign(
        &mut goal,
        &approved,
        goal::Assignment {
            current: route,
            work,
            operation: format!("accept-{n}"),
            batch: "first".into(),
            binding: frozen.clone(),
        },
    )?
    else {
        return Err("受理失败，须重新准备和确认".into());
    };
    let product = Product {
        frozen,
        binding,
        admission: head.clone(),
        records: RefCell::default(),
        versions: RefCell::default(),
        awaiting_confirmation: Cell::new(false),
        output: RefCell::default(),
    };
    let view = View::replay(&head, host.history(head.work())?)?;
    let a = view.admission();
    let (s, method) = product.binding.get(&a.binding).ok_or("找不到原方法")?;
    if s.version != approved
        || method.definition().revision != a.method_revision
        || method.definition().id != a.method
        || a.steps.len() != 2
        || a.steps[0].id != "implement"
        || a.steps[1].id != "verify"
    {
        return Err("方法与确认不符".into());
    }
    Ok((head, Evidence::new(product)))
}

#[cfg(test)]
mod tests;
