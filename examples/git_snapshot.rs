//! 在自建临时 Git 仓库中先只读核对脏改，再模拟两个分别获准的写入。
//! 采集和比对均不执行 Git。仅样本初始化使用本机 Git。
use loushang::hosting::{
    Cancellation, Command, Effect, Error, Grant, Operation, Workspace,
    git::{Attribution, GitDiff, GitSnapshot, InspectError},
};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, time::Duration};

fn setup(root: &Path) -> std::io::Result<()> {
    let git = |args: &[&str]| -> std::io::Result<()> {
        let status = std::process::Command::new("/usr/bin/git")
            .env_clear()
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "user.name=Example",
                "-c",
                "user.email=example@example.invalid",
            ])
            .args(args)
            .current_dir(root)
            .status()?;
        if !status.success() {
            return Err(std::io::Error::other("fixture setup failed"));
        }
        Ok(())
    };
    git(&[
        "init",
        "-q",
        "--template=",
        "--object-format=sha1",
        "--initial-branch=main",
    ])?;
    fs::write(root.join("note"), "base\n")?;
    git(&["add", "note"])?;
    git(&["commit", "-qm", "initial"])?;
    fs::write(root.join("note"), "base\nstaged\n")?;
    git(&["add", "note"])?;
    fs::write(root.join("note"), "base\nstaged\nlocal\n")?;
    fs::write(root.join("draft"), "untracked\n")
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().canonicalize()?;
    setup(&root)?;
    let grants = ["note", "draft"].map(|name| Grant {
        path: name.into(),
        writable: false,
    });
    let workspace = Workspace::open(
        &root,
        grants.to_vec(),
        Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: Duration::from_secs(1),
        },
    )?;
    // The host has separately authorized reading Git metadata at this root.
    let token = Cancellation::new();
    let capture = || GitSnapshot::capture(&root, &workspace, &token);
    let baseline = capture()?;
    println!("提交 {}，仅显示宿主授权的两个文件", baseline.commit());
    for file in baseline.statuses() {
        println!(
            "{} 暂存 {:?} 工作树 {:?}",
            file.path, file.staged, file.working
        );
    }
    // Simulate another editor changing an already untracked file.
    fs::write(root.join("draft"), "updated outside this session\n")?;
    let next = match capture() {
        Ok(snapshot) => snapshot,
        Err(InspectError::Unsupported | InspectError::Workspace(Error::Limit)) => {
            eprintln!(
                "无法完整核对，保留此前提交 {} 的观察。停止后续操作并重新确认格式、范围及许可。",
                baseline.commit()
            );
            return Ok(());
        }
        Err(InspectError::Changed) => return Err("采集时仓库有变动，请重新核对".into()),
        Err(e) => return Err(e.into()),
    };
    let diff = report("只读清单", &baseline, &next)?;
    for item in diff.paths {
        if item.working_entry_changed {
            println!(
                "{} 工作树有变化，来源核对结果 {:?}",
                item.path, item.attribution
            );
        }
    }
    verify_write(&root, &token).await
}

fn report(label: &str, before: &GitSnapshot, after: &GitSnapshot) -> Result<GitDiff, InspectError> {
    let diff = before.compare(after)?;
    println!(
        "{label}，HEAD 变化 {}，索引字节变化 {}",
        diff.head_changed, diff.index_bytes_changed
    );
    Ok(diff)
}

fn note_attribution(diff: &GitDiff) -> Result<Attribution, &'static str> {
    diff.paths
        .iter()
        .find(|row| row.path == "note")
        .map(|row| row.attribution)
        .ok_or("没有 note 的观察结果，请重新核对")
}

// Only the private fixture simulates two separately approved replacements.
// Keep the original receipt. A comparison never authorizes undo.
async fn verify_write(root: &Path, token: &Cancellation) -> Result<(), Box<dyn std::error::Error>> {
    let open = || {
        Workspace::open(
            root,
            vec![Grant {
                path: "note".into(),
                writable: true,
            }],
            Command {
                argv: vec!["/usr/bin/true".into()],
                timeout: Duration::from_secs(1),
            },
        )
    };
    let mut owner = open()?;
    let mut peer = open()?;
    let before = GitSnapshot::capture(root, &owner, token)?;
    // 演示仅在内存中保留完整回执。实际宿主应关联原意图持久保存。
    let mut receipts = Vec::new();
    for (writer, append) in [(&mut owner, true), (&mut peer, false)] {
        let own_before = GitSnapshot::capture(root, writer, token)?;
        let source = writer.read("note")?;
        let digest = format!("{:x}", Sha256::digest(&source));
        if !own_before
            .statuses()
            .any(|row| row.path == "note" && row.digest == digest)
        {
            return Err("提案源内容已变化，请停止并重新审阅".into());
        }
        // 第二次仅为临时仓库模拟同文替换。每位写者从自己的新基准生成提案。
        let text = if append { source + "fix\n" } else { source };
        let plan = writer.plan(Operation::Write {
            path: "note".into(),
            text,
        })?;
        if plan.fingerprint() != own_before.workspace_fingerprint() {
            return Err("计划输入已变化，请重新提案".into());
        }
        println!("仅模拟批准以下临时仓库差异\n{}", plan.preview());
        receipts.push(writer.execute(plan, token).await?);
        let Some(Effect::Written { after, .. }) = receipts.last() else {
            return Err("未取得写入回执".into());
        };
        let observation = GitSnapshot::capture(root, writer, token)?;
        let receipt_match = observation
            .statuses()
            .any(|row| row.path == "note" && row.digest == *after);
        let current = note_attribution(&report("本次写入 note", &own_before, &observation)?)?;
        let relation = note_attribution(&report("相对最初的 note", &before, &observation)?)?;
        println!(
            "当前摘要与写入回执吻合 {receipt_match}，本次执行者 {current:?}，相对原实例基准 {relation:?}"
        );
        if !receipt_match || current != Attribution::MatchesWrite {
            return Err("停止后续写入，请核对原意图、回执与 note 的当前状态".into());
        }
        if relation == Attribution::Unattributed {
            println!("另一实例的写入只凭它自己的回执核对");
        }
    }
    let current = GitSnapshot::capture(root, &owner, token)?;
    let change = report("原实例复核 note", &before, &current)?;
    println!(
        "同文替换后原实例的核对结果 {:?}，不据此撤销",
        note_attribution(&change)?
    );
    Ok(())
}
