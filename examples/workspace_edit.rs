//! An existing configuration with two incorrect values and a user comment.
//! Only the private fixture simulates decisions. Real hosts must reauthorize,
//! bind each decision to its exact call and persist intent before execute.
use loushang::hosting::{
    Cancellation, Command, Effect, Error, Grant, Operation, Workspace,
    discovery::{Discovery, Query},
    edit::Replacement,
};
use std::{fs, time::Duration};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let project = tempfile::tempdir()?;
    let root = project.path().canonicalize()?;
    let target = "config/order.toml";
    let initial = "# 用户保留的本地设置\nprice = 10\ntax = 10\nreserve = 10\n";
    let expected = "# 用户保留的本地设置\nprice = 100\ntax = 8\nreserve = 10\n";
    fs::create_dir(root.join("config"))?;
    fs::write(root.join(target), initial)?;
    fs::write(root.join("expected.toml"), expected)?;

    let cancel = Cancellation::new();
    let search = Discovery::open(&root, "config", &["toml"])?;
    let hits = search.inspect(Query::Literal("10"), &cancel)?;
    let [file] = hits.files() else {
        return Err("请先核实候选文件".into());
    };
    if hits.has_omissions() || file.path() != target {
        return Err("请先核实范围和目标".into());
    }

    // The trusted host separately authorizes this exact file and check.
    let mut workspace = Workspace::open(
        &root,
        vec![
            Grant {
                path: target.into(),
                writable: true,
            },
            Grant {
                path: "expected.toml".into(),
                writable: false,
            },
        ],
        Command {
            argv: vec!["/usr/bin/cmp".into(), target.into(), "expected.toml".into()],
            timeout: Duration::from_secs(2),
        },
    )?;
    let source = workspace.edit_source(target, &cancel)?;
    if search.read(file, &cancel)? != source.text() {
        return Err("原文已变，请重新定位".into());
    }
    let [price, tax, _reserve] = file.locations() else {
        return Err("请先核实匹配项".into());
    };
    let first = Replacement {
        byte: price.byte,
        expected: "10",
        text: "100",
    };
    let denied = workspace.plan_edit(&source, std::slice::from_ref(&first), &cancel)?;
    println!("第一次提案，仅修改价格，拒绝执行\n{}", denied.preview());
    drop(denied);
    let second = Replacement {
        byte: tax.byte,
        expected: "10",
        text: "8",
    };
    let revised = workspace.plan_edit(&source, &[first, second], &cancel)?;
    println!(
        "新提案 {}，等待单独审批\n{}",
        revised.version(),
        revised.preview()
    );
    if !matches!(revised.operation(), Operation::Write {path,text} if path==target && text==expected)
    {
        return Err("计划与要求不一致，停止审批".into());
    }
    // Simulated approval of the complete revised change in this fixture.
    // A real host must keep the entire Written receipt (before, after, diff)
    // with its original intent. This local display prints only the new digest.
    match workspace.execute(revised, &cancel).await {
        Ok(Effect::Written { after, .. }) => println!("写入回执摘要 {after}"),
        Ok(_) => return Err("回执类型异常，停止".into()),
        Err(Error::Conflict) => return Err("输入或锁已变，重新取源并审批".into()),
        Err(Error::Unknown) => return Err("写入结果待核实，禁止自动重试".into()),
        Err(e) => return Err(e.into()),
    }
    if workspace.read(target)? != expected {
        return Err("结果已变或与预期不符，请核实".into());
    }
    println!("仅修改了指定两处，示例未启动独立检查命令。");
    Ok(())
}
