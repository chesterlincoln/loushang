//! 已获准向本地替身披露这一份合成文件。仅登记内置读取。
#[path = "file_task/local.rs"]
mod local;
use local::{Error, Script};
use loushang::{
    agent::{Exit, Failure},
    harness::{
        Action, Binding, Entry,
        governance::{Interaction, Product, Start},
        managed::{Access, Control, Managed},
        plugins::Registry,
        tools::Registration,
    },
    hosting::{Grant, WorkspaceRoots},
    production::coding::{
        Coding,
        project::{Profile, Project},
    },
};
use serde_json::json;
use std::io::{self, Write};

struct Reader<'a>(&'a WorkspaceRoots, Binding);

impl Control for Reader<'_> {
    fn permits(&self, b: &Binding, a: Access<'_>) -> bool {
        if b != &self.1 {
            return false;
        }
        match a {
            Access::Bind(_, names) => names == ["read"],
            Access::Read | Access::Run { recorded: false } => true,
            Access::Publish(rows) => {
                matches!(rows,[r] if r.name=="read" && r.source=="coding" && r.allowed)
            }
            _ => false,
        }
    }
}

#[async_trait::async_trait]
impl Interaction for Reader<'_> {
    fn verify(&self) -> Result<(), Failure> {
        self.0.verify().map_err(|_| Failure::Policy)
    }
    fn committed(&mut self, _: &Entry) {}
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        None
    }
}

fn request(coding: &Coding) -> Script {
    Script {
        tools: coding.tools(),
        system: coding.instructions(),
        args: json!({"path":"sum.rs"}),
        reply: |failed, text| {
            (!failed && text == "fn sum() -> u32 { 0 }\n").then_some("sum.rs 返回固定值 0。")
        },
    }
}

fn reader(task: &Project) -> Result<Coding, Error> {
    let approved = [Grant {
        path: "sum.rs".into(),
        writable: false,
    }];
    let files = task.files(Profile::ReadOnly, &approved, approved.to_vec())?;
    Ok(Coding::for_files(files, Registry::new(&[])?)?)
}

async fn explain(home: &tempfile::TempDir, roots: &WorkspaceRoots) -> Result<(), Error> {
    let task = Project::open(roots, "为什么总额总是零？")?;
    let mut coding = reader(&task)?;
    let (writer, model) = local::open(home, &coding)?;
    let turn = request(&coding).turn(&model);
    let mut host = Reader(roots, writer.binding().clone());
    let (mut run, mut recovery) = Managed::bind(writer, &mut coding, &mut host, model, &["read"])?;
    let result = ask(&mut run, &task, turn).await;
    drop(run);
    if recovery.take()?.is_some() {
        return Err("只读分析出现未决操作".into());
    }
    result?;
    report(home, &coding, roots)
}

async fn ask(
    run: &mut Managed<'_>,
    task: &Project,
    turn: loushang::harness::governance::Turn,
) -> Result<(), Error> {
    let initial = run.status()?.selection;
    let view = run.publish(
        &initial,
        &[Registration {
            name: "read".into(),
            source: "coding".into(),
            allowed: true,
        }],
    )?;
    let result = run
        .start(&view, "analysis", task.request(), turn, None)
        .await?;
    if !matches!(result,Start::Finished(report) if report.exit==Exit::Complete) {
        return Err("本次临时分析未能确认".into());
    }
    Ok(())
}

fn report(home: &tempfile::TempDir, coding: &Coding, roots: &WorkspaceRoots) -> Result<(), Error> {
    let (log, _) = local::open(home, coding)?;
    let answer = log
        .since(0)?
        .iter()
        .find_map(|e| match &e.action {
            Action::Assistant { text, calls } if calls.is_empty() => Some(text),
            _ => None,
        })
        .ok_or("未收到分析结果")?;
    roots.verify()?;
    let mut out = io::stdout().lock();
    writeln!(out, "{answer}\n本地只读分析，未运行检查。")?;
    Ok(out.flush()?)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Error> {
    let (home, roots) = local::sample()?;
    let result = explain(&home, &roots).await;
    roots.try_release().map_err(|(e, _)| e)?;
    home.close()?;
    result
}
