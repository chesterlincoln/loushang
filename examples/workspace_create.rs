//! Simulated approval in a private fixture. The host independently admits
//! the exact new name, parent, metadata inspection and Git before Target::open.
use loushang::hosting::{
    Cancellation, Command, Error as WorkspaceError, Grant, Workspace,
    create::{Error, Presence, Target},
    git::{GitSnapshot, Staged, Working},
};
use sha2::{Digest, Sha256};
use std::{error::Error as Failure, fs, path::Path, time::Duration};

fn fixture(root: &Path) -> Result<(), Box<dyn Failure>> {
    fs::create_dir(root.join("tests"))?;
    fs::write(
        root.join("price.rs"),
        "pub fn total(n: u32) -> u32 { n * 10 }\n",
    )?;
    for args in [
        &[
            "init",
            "-q",
            "--template=",
            "--initial-branch=main",
            "--object-format=sha1",
        ][..],
        &["add", "price.rs"],
        &["commit", "-qm", "base"],
    ] {
        let run = std::process::Command::new("/usr/bin/git")
            .env_clear()
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
            ])
            .args(args)
            .current_dir(root)
            .status()?;
        if !run.success() {
            return Err("临时仓库初始化未完成".into());
        }
    }
    Ok(())
}
fn open(root: &Path, names: &[&str]) -> Result<Workspace, WorkspaceError> {
    Workspace::open(
        root,
        names
            .iter()
            .map(|name| Grant {
                path: name.to_string(),
                writable: false,
            })
            .collect(),
        Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: Duration::from_secs(1),
        },
    )
}
fn main() -> Result<(), Box<dyn Failure>> {
    let temp = tempfile::tempdir()?;
    let root = temp.path().canonicalize()?;
    fixture(&root)?;
    let name = "tests/total.rs";
    let cancel = Cancellation::new();
    let mut w = open(&root, &["price.rs"])?;
    let base = GitSnapshot::capture(&root, &w, &cancel)?;
    let mut target = Target::open(&root, &w, name, &cancel)?;
    if target.fingerprint() != base.workspace_fingerprint() {
        return Err("输入变化，重新定位".into());
    }
    let first = target.plan(&w, "#[test] fn total() {}\n", &cancel)?;
    println!("拒绝空测试\n{}", first.preview());
    drop(first);
    let text = "#[path = \"../price.rs\"] mod price;\n#[test] fn total() { assert_eq!(price::total(2), 20); }\n";
    let plan = target.plan(&w, text, &cancel)?;
    if plan.path() != name || plan.text() != text {
        return Err("待审内容不符".into());
    }
    println!("另提新测试\n{}", plan.preview());
    // A real host must record this intent with the original caller, session,
    // active authorization and a fresh approval before consuming the plan.
    let intent = (
        name,
        text,
        plan.version().to_owned(),
        plan.preview().to_owned(),
    );
    let receipt = match target.execute(&mut w, plan, &cancel) {
        Ok(receipt) => receipt,
        Err(Error::Workspace(WorkspaceError::Conflict)) => {
            return Err("存在竞争，保留当前内容并停止".into());
        }
        Err(Error::Workspace(WorkspaceError::Unknown)) => {
            eprintln!(
                "发布未决，当前占位核实结果 {:?}，不重试或删除",
                target.observe(&w, &cancel)
            );
            return Err("请核实原意图、实际对象及同步状态".into());
        }
        Err(e) => return Err(e.into()),
    };
    if receipt.path() != intent.0
        || receipt.version() != intent.2
        || receipt.diff() != intent.3
        || receipt.digest() != format!("{:x}", Sha256::digest(intent.1))
        || target.observe(&w, &cancel)? != Presence::MatchesCreation
    {
        return Err("回执或当前对象不符，停止并核实".into());
    }
    let previous = GitSnapshot::capture(&root, &w, &cancel)?;
    let changes = base.compare(&previous)?;
    if changes.head_changed
        || changes.index_bytes_changed
        || changes
            .paths
            .iter()
            .any(|p| p.head_entry_changed || p.staged_entry_changed || p.working_entry_changed)
    {
        return Err("原有输入、HEAD 或索引已变，停止并核实".into());
    }
    // The host keeps the complete receipt and independently admits the new
    // file as read-only. The original Workspace still cannot read it.
    let reader = open(&root, &["price.rs", name])?;
    let now = GitSnapshot::capture(&root, &reader, &cancel)?;
    let row = now
        .statuses()
        .find(|s| s.path == name)
        .ok_or("缺少目标行")?;
    if row.staged != Staged::Clean
        || row.working != Working::Untracked
        || row.digest != receipt.digest()
        || reader.read(name)? != text
        || target.observe(&w, &cancel)? != Presence::MatchesCreation
    {
        return Err("新文件已变化，核实后写".into());
    }
    println!(
        "原清单未变，另行准入后确认未跟踪的新文件 {}，未运行测试命令",
        receipt.path()
    );
    Ok(())
}
