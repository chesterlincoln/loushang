//! 合成产品已有独立实施人与检查人。只处理一个固定 CSV 样本。
mod goal_support;
mod work_support;
use loushang::harnesswork::{Error, Event, Ledger, Receipt, attempts::*};
use work_support::*;

fn main() -> Result<(), AnyError> {
    let (mut ledger, mut head, records) = admitted()?;
    for (version, bytes) in [("v1", "a,b\n"), ("v2", "\"a,b\"\n")] {
        let produce = Attempt {
            operation: format!("apply-{version}"),
            step: "implement".into(),
            actor: "lin".into(),
            effect: format!("write-{version}"),
            subject: None,
        };
        let intent = ledger.attempt(&head, produce.clone(), &records)?;
        ledger.claim(&intent)?;
        let artifact = records.reader().publish(version, bytes)?;
        // 同一步的普通记录可能先到，不能代替结果，也不能占用结果的预留。
        ledger.note(&intent, &format!("note-{version}"), "implement")?;
        let report = ledger.link_result(&intent, Finding::Produced(artifact), &records)?;
        let change = ledger.report(&report.link, report.clone(), &records)?;

        let check = Attempt {
            operation: format!("check-{version}"),
            step: "verify".into(),
            actor: "chen".into(),
            effect: format!("inspect-{version}"),
            subject: Some(change.clone()),
        };
        let intent = ledger.attempt(&change, check.clone(), &records)?;
        ledger.claim(&intent)?;
        let result = check_sample(records.reader())?;
        let report = ledger.link_result(&intent, result, &records)?;
        head = ledger.report(&report.link, report.clone(), &records)?;
        let Progress::Observed(_, Finding::Checked { artifact, verdict }) =
            ledger.inspect(&head, &records)?
        else {
            return Err("检查结果待核实".into());
        };
        let source = source_position(&ledger, &report.link)?;
        trace(&ledger, &report)?;
        println!(
            "{} 独立检查 {verdict:?}，依据为会话 {} 的原记录 {}",
            artifact.version, source.origin.session, source.position
        );
        if (version == "v1" && verdict != Verdict::Rejected)
            || (version == "v2" && verdict != Verdict::Passed)
        {
            return Err("复核与样本不符".into());
        }
        if verdict == Verdict::Passed {
            break;
        }
        // 模拟产品核实失败依据、重新授权本次工作内的修正。
    }
    // 独立检查后，有人又改了样本。过去的通过仍可查，但不能沿用。
    records.reader().publish("v3", "a,b\n")?;
    match ledger.inspect(&head, &records) {
        Err(Error::Outdated) => {
            let history = ledger.history(head.work())?;
            let view = loushang::harnesswork::View::replay(&head, history)?;
            if let Progress::Observed(_, Finding::Checked { artifact, verdict }) = view.progress() {
                println!(
                    "历史 {} {verdict:?}，当前样本已换版，旧检查已过期",
                    artifact.version
                );
            }
        }
        _ => return Err("未识别版本变化".into()),
    }
    Ok(())
}

fn check_sample(product: &Product) -> Result<Finding, AnyError> {
    let artifact = product.output.borrow().clone().ok_or("样本缺失")?;
    let text = product.sample(&artifact).map_err(|_| "找不到受测样本")?;
    let verdict = if text == "\"a,b\"\n" {
        Verdict::Passed
    } else {
        Verdict::Rejected
    };
    Ok(Finding::Checked {
        artifact: artifact.clone(),
        verdict,
    })
}
fn source_position(
    ledger: &Ledger,
    receipt: &Receipt,
) -> Result<loushang::harnesswork::Source, AnyError> {
    let entry = ledger
        .history(receipt.work())?
        .get(receipt.sequence() as usize)
        .filter(|e| e.receipt() == receipt)
        .ok_or("缺少交接")?;
    let Event::Linked(link) = entry.event() else {
        return Err("不是来源交接".into());
    };
    Ok(link.source.clone())
}

fn trace(ledger: &Ledger, report: &Report) -> Result<(), AnyError> {
    let history = ledger.history(report.attempt.work())?;
    let get = |receipt: &Receipt| {
        history
            .get(receipt.sequence() as usize)
            .filter(|e| e.receipt() == receipt)
            .map(|e| e.event())
            .ok_or("历史位置不匹配")
    };
    let Event::Attempted(check) = get(&report.attempt)? else {
        return Err("缺检查意图".into());
    };
    let subject = check.subject.as_ref().ok_or("缺检查对象")?;
    let Event::Reported(change, _) = get(subject)? else {
        return Err("缺生产报告".into());
    };
    let Event::Attempted(writer) = get(&change.attempt)? else {
        return Err("缺生产意图".into());
    };
    let source = source_position(ledger, &change.link)?;
    println!(
        "{} 复查 {} 的操作 {}，原产物来自 {} 第 {} 条",
        check.actor, writer.actor, writer.effect, source.origin.session, source.position
    );
    Ok(())
}

impl Product {
    pub fn publish(&self, version: &str, text: &str) -> Result<Artifact, AnyError> {
        let mut contents = self.versions.borrow_mut();
        if contents.contains_key(version) {
            return Err("产物代次已占用".into());
        }
        contents.insert(version.into(), text.into());
        let artifact = Artifact {
            id: "patch".into(),
            version: version.into(),
        };
        self.output.replace(Some(artifact.clone()));
        Ok(artifact)
    }
}

#[test]
fn rolling_back_content_requires_a_fresh_generation() {
    let (_, head, records) = admitted().unwrap();
    let product = records.reader();
    let first = product.publish("v1", "alpha").unwrap();
    product.publish("v2", "beta").unwrap();
    assert!(product.publish("v1", "alpha").is_err());
    let now = product.publish("v3", "alpha").unwrap();
    assert_eq!(product.sample(&first), product.sample(&now));
    assert_ne!(first, product.current(head.work()).unwrap());
}
