use loushang::harnesswork::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let scope = Scope {
        product: "coding".into(),
        workspace: "project-a".into(),
    };
    let mut ledger = Ledger::new(scope.clone())?;
    let work = WorkId {
        scope,
        id: "repair-31".into(),
    };
    let origin = Origin {
        store: "local-5".into(),
        session: "session-a".into(),
        branch: "main".into(),
    };
    let accepted = ledger.accept(Admission {
        operation: "accept-31".into(),
        work: work.clone(),
        target: "import".into(),
        revision: 1,
        batch: "fix-3".into(),
        method: "repair".into(),
        method_revision: 3,
        binding: "prepared-7".into(),
        steps: vec![
            Step {
                id: "fix".into(),
                role: "dev".into(),
            },
            Step {
                id: "check".into(),
                role: "review".into(),
            },
        ],
        origins: vec![origin.clone()],
    })?;
    let previous = ledger.history(&work)?.to_vec();
    let link = Link {
        operation: "attach-6".into(),
        step: "fix".into(),
        source: Source {
            work: work.clone(),
            origin: origin.clone(),
            position: 6,
            version: "diff-2".into(),
        },
    };
    // 模拟已确认后响应丢失。真实宿主先核对当前授权，再查操作及原参数。
    let writer_head = ledger.link(&accepted, link.clone())?;
    // 在原请求方找回回执之前，工作所有者已确认下一条记录。
    let later = ledger.link(
        &writer_head,
        Link {
            operation: "attach-10".into(),
            step: "check".into(),
            source: Source {
                work: work.clone(),
                origin,
                position: 10,
                version: "result-3".into(),
            },
        },
    )?;
    let cut = ledger.find("attach-6").ok_or("没有可见回执，待核实")?;
    let original = ledger.link(&accepted, link)?;
    if original != cut {
        return Err("原操作不匹配".into());
    }
    match View::replay(&cut, &previous) {
        Err(Error::History) => println!("旧副本不含已确认的交接，重新读取该工作。"),
        Err(e) => return Err(e.into()),
        Ok(_) => return Err("旧副本不应覆盖新截点".into()),
    }
    let history = ledger.history(&work)?;
    // 完整账本可能已前进。按独立取得的回执截取对应前缀，再验证其完整性。
    let end = usize::try_from(cut.sequence())?;
    let prefix = history.get(..=end).ok_or(Error::History)?;
    let old = View::replay(&cut, prefix)?;
    let current = View::replay(&later, history)?;
    println!(
        "工作 {}，批次 {}，原回执截至序号 {}，另查到后续截点 {}",
        work.id,
        old.admission().batch,
        old.head().sequence(),
        current.head().sequence()
    );
    Ok(())
}
