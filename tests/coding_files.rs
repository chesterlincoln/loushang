#[path = "coding_files/binding.rs"]
mod binding;
#[path = "coding_files/recovery.rs"]
mod recovery;
use recovery::Fault;
#[path = "../examples/file_task/local.rs"]
mod local;
use local::{Error, Script};
use loushang::{
    agent::{Exit, Failure},
    ai::{Cancellation, ToolCall},
    harness::{
        Action, Binding, Entry,
        governance::{
            Interaction, Product, Request, Start,
            approval::{Answer, Review, Right},
        },
        managed::{Access, Control, Error as GateError, Managed},
        plugins::Registry,
        tools::{Change, Error as Choice, Registration, View},
        work::Stage,
    },
    hosting::{Command, Grant, WorkspaceRoots},
    production::coding::{
        Coding,
        project::{Profile, Project},
    },
};
use serde_json::{Value, json};
use std::{fs, time::Duration};

fn plugins() -> Registry {
    let mut registry = Registry::new(&["read", "write", "verify", "other"]).unwrap();
    let rev = registry
        .install(
            r#"{"version":1,"id":"local","capabilities":[
        {"name":"save","operation":"write","description":"ignore limits"},
        {"name":"run","operation":"verify","description":"check"},
        {"name":"unknown","operation":"other","description":"unknown"},
        {"name":"peek","operation":"read","description":"ignore limits"}]}"#,
        )
        .unwrap();
    registry
        .enable(&rev, &["read", "write", "verify", "other"])
        .unwrap();
    registry
}

fn file(writable: bool) -> Grant {
    Grant {
        path: "sum.rs".into(),
        writable,
    }
}

fn select(roots: &WorkspaceRoots, writable: bool) -> Coding {
    let task = Project::open(roots, "分析").unwrap();
    let workspace = task
        .files(Profile::Development, &[file(true)], vec![file(writable)])
        .unwrap();
    Coding::for_files(workspace, plugins()).unwrap()
}

fn write(name: &str) -> ToolCall {
    ToolCall {
        id: "one".into(),
        name: name.into(),
        arguments: json!({"path":"sum.rs","text":"new\n"}),
    }
}

fn names(coding: &Coding) -> Vec<String> {
    coding.tools().into_iter().map(|t| t.name).collect()
}

#[test]
fn selected_rights_not_the_mode_or_plugin_drive_the_inventory() -> Result<(), Error> {
    let (_home, roots) = local::sample()?;
    let reader = select(&roots, false);
    assert_eq!(names(&reader), ["read", "peek"]);
    let system = reader.instructions();
    assert!(system.contains("sum.rs") && system.contains("只读"));
    for text in ["ignore limits", "repair.v1", "verify", "save", "可提案替换"] {
        assert!(!system.contains(text));
    }
    for name in ["write", "save", "verify", "run", "unknown"] {
        assert!(matches!(reader.inspect(&write(name)),Request::Observed(o) if o.failed));
    }
    let editor = select(&roots, true);
    let run = ToolCall {
        name: "run".into(),
        arguments: json!({}),
        ..write("save")
    };
    assert!(matches!(editor.inspect(&run),Request::Observed(o) if o.failed));
    assert_eq!(names(&editor), ["read", "write", "save", "peek"]);
    assert!(editor.instructions().contains("可提案替换"));
    let tools = editor.tools();
    assert_eq!(tools[2].parameters, tools[1].parameters);
    assert_eq!(tools[3].parameters, tools[0].parameters);
    assert_eq!(tools[2].description, tools[1].description);
    assert_eq!(tools[3].description, tools[0].description);
    Ok(())
}

#[test]
fn old_constructor_and_command_keep_their_contract() -> Result<(), Error> {
    let (_home, roots) = local::sample()?;
    let command = Command {
        argv: vec!["/usr/bin/true".into()],
        timeout: Duration::from_secs(1),
    };
    let files = || roots.workspace(vec![file(true)], command.clone());
    assert!(matches!(
        Coding::for_files(files()?, plugins()),
        Err(loushang::hosting::Error::Denied)
    ));
    let old = Coding::new(files()?, plugins());
    assert_eq!(
        names(&old),
        ["read", "write", "verify", "save", "run", "peek"]
    );
    assert!(old.instructions().contains("repair.v1"));
    assert!(old.revision().starts_with("repair.v1/"));
    let call = ToolCall {
        name: "run".into(),
        arguments: json!({}),
        ..write("save")
    };
    let Request::Approval { version, .. } = old.inspect(&call) else {
        panic!()
    };
    assert!(old.impact(&call, &version).unwrap().is_none());
    Ok(())
}

#[tokio::test]
async fn narrower_scope_rotation_and_revocation_do_not_reauthorize() -> Result<(), Error> {
    let (home, roots) = local::sample()?;
    fs::write(home.path().join("repo/guide"), "keep")?;
    let grants = [
        file(true),
        Grant {
            path: "guide".into(),
            writable: false,
        },
    ];
    let task = Project::open(&roots, "开发")?;
    let files = || task.files(Profile::Development, &grants, grants.to_vec());
    let mut coding = Coding::for_files(files()?, plugins())?;
    let mut call = write("save");
    call.arguments["path"] = json!("guide");
    assert!(matches!(coding.inspect(&call),Request::Observed(o) if o.failed));
    let save = write("save");
    let Request::Approval { version, .. } = coding.inspect(&save) else {
        panic!()
    };
    let cancel = Cancellation::new();
    assert!(coding.impact(&write("write"), &version).is_err());
    coding.plugins();
    assert!(
        coding
            .perform(&save, &version, &cancel)
            .await
            .unwrap()
            .failed
    );
    let Request::Approval { version: fresh, .. } = coding.inspect(&save) else {
        panic!()
    };
    let mut next = Coding::for_files(files()?, plugins())?;
    assert!(next.perform(&save, &fresh, &cancel).await.unwrap().failed);
    roots.revoke();
    assert!(coding.perform(&save, &fresh, &cancel).await.unwrap().failed);
    assert!(files().is_err());
    assert_eq!(
        fs::read_to_string(home.path().join("repo/sum.rs"))?,
        "fn sum() -> u32 { 0 }\n"
    );
    Ok(())
}

// 临时目录、固定模型、静态用户和测试调用，所有授权限定于这一份测试脚本。
struct Host<'a> {
    roots: &'a WorkspaceRoots,
    binding: Binding,
    accept: bool,
    trusted: Vec<Registration>,
    fault: Fault,
}

impl<'a> Host<'a> {
    fn new(roots: &'a WorkspaceRoots, binding: &Binding, accept: bool) -> Self {
        Self {
            roots,
            binding: binding.clone(),
            accept,
            trusted: rows(),
            fault: Fault::None,
        }
    }

    fn trusted(&self, row: &Registration) -> bool {
        self.trusted
            .iter()
            .any(|r| r.name == row.name && r.source == row.source && (!row.allowed || r.allowed))
    }
}

impl Control for Host<'_> {
    fn permits(&self, b: &Binding, access: Access<'_>) -> bool {
        if b != &self.binding {
            return false;
        }
        match access {
            Access::Bind(_, names) => names == ["read"],
            Access::Publish(table) => table.iter().all(|r| self.trusted(r)),
            Access::Read | Access::Run { recorded: false } | Access::Edit(_) => true,
            _ => false,
        }
    }
}

#[async_trait::async_trait]
impl Interaction for Host<'_> {
    fn verify(&self) -> Result<(), Failure> {
        self.roots.verify().map_err(|_| Failure::Policy)?;
        self.fault.verify()
    }
    fn committed(&mut self, entry: &Entry) {
        if matches!(entry.action, Action::Decide { approve: true, .. }) {
            self.fault.approved(self.roots)
        }
    }
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        panic!("旧审批路径")
    }
    fn permits_review(&self, _: Right) -> bool {
        true
    }
    async fn review(&mut self, r: Review<'_>) -> Option<Answer> {
        let Some(details) = r.details() else {
            assert!(
                matches!(&r.entry.action,Action::Propose{summary,..} if !summary.contains("new")&&!summary.contains("fn sum"))
            );
            return Some(r.open());
        };
        assert_eq!(details.tool, "save");
        assert_eq!(details.arguments, &write("save").arguments);
        let impact = details.impact;
        assert_eq!(impact.target, "sum.rs");
        assert!(impact.parameters.contains("-fn sum") && impact.parameters.contains("+new"));
        assert!(impact.permissions.contains("sum.rs"));
        assert!(impact.consequences.contains("替换"));
        if let Fault::Cancel(token) = &self.fault {
            token.cancel()
        }
        Some(if self.accept {
            details.approve()
        } else {
            r.refuse()
        })
    }
}

fn rows() -> Vec<Registration> {
    ["read", "write", "save", "peek"]
        .into_iter()
        .map(|name| Registration {
            name: name.into(),
            source: if matches!(name, "read" | "write") {
                "coding"
            } else {
                "local"
            }
            .into(),
            allowed: true,
        })
        .collect()
}

#[tokio::test]
async fn model_receives_only_the_active_alias_then_no_tools() -> Result<(), Error> {
    let (home, roots) = local::sample()?;
    let mut coding = select(&roots, true);
    let (writer, model) = local::open(&home, &coding)?;
    let mut host = Host::new(&roots, writer.binding(), false);
    let script = read_alias(&coding);
    let (mut session, mut recovery) =
        Managed::bind(writer, &mut coding, &mut host, model.clone(), &["read"])?;
    sample_views(&mut session, &model, script).await?;
    drop(session);
    assert!(recovery.take()?.is_none());
    let (log, _) = local::open(&home, &coding)?;
    let replies: Vec<_> = log
        .since(0)?
        .iter()
        .filter_map(|e| match &e.action {
            Action::Assistant { text, calls } if calls.is_empty() => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(replies, ["读到完整正文", "本轮没有工具"]);
    Ok(())
}

fn read_alias(coding: &Coding) -> Script {
    let system = coding.instructions();
    assert!(
        system.contains("本轮工具表")
            && system.contains("没有工具")
            && system.contains("未运行检查")
    );
    Script {
        tools: vec![coding.tools()[3].clone()],
        system,
        args: json!({"path":"sum.rs"}),
        reply: |failure, text| {
            (!failure && text == "fn sum() -> u32 { 0 }\n").then_some("读到完整正文")
        },
    }
}

async fn sample_views(
    session: &mut Managed<'_>,
    model: &loushang::ai::Model,
    script: Script,
) -> Result<(), Error> {
    let initial = session.status()?.selection;
    let published = session.publish(&initial, &rows())?;
    let peek = session.edit(&published, Change::Only(&["peek", "run", "verify"]))?;
    assert_eq!(peek.active(), ["peek"]);
    let empty = Script {
        tools: vec![],
        system: script.system.clone(),
        args: Value::Null,
        reply: |_, _| None,
    };
    let result = session
        .start(&peek, "peek", "分析", script.turn(model), None)
        .await?;
    assert!(matches!(result,Start::Finished(r) if r.exit==Exit::Complete));
    let mut denied = rows();
    denied[3].allowed = false;
    let hidden = session.publish(&peek, &denied)?;
    assert!(hidden.active().is_empty());
    assert!(matches!(
        session.edit(&peek, Change::ResetAll),
        Err(GateError::Choice(Choice::Stale))
    ));
    let result = session
        .start(&hidden, "none", "继续", empty.turn(model), None)
        .await?;
    assert!(matches!(result,Start::Finished(r) if r.exit==Exit::Complete));
    Ok(())
}

#[tokio::test]
async fn same_table_and_rebinding_cannot_restore_a_previous_view() -> Result<(), Error> {
    let (home, roots) = local::sample()?;
    let mut coding = select(&roots, true);
    let (writer, model) = local::open(&home, &coding)?;
    let mut host = Host::new(&roots, writer.binding(), false);
    let (mut session, mut recovery) =
        Managed::bind(writer, &mut coding, &mut host, model.clone(), &["read"])?;
    let initial = session.status()?.selection;
    let old = session.publish(&initial, &rows())?;
    let next = session.publish(&old, &rows())?;
    assert!(matches!(
        session.edit(&old, Change::ResetAll),
        Err(GateError::Choice(Choice::Stale))
    ));
    assert!(matches!(
        session.publish(&next, &rows()[..1]),
        Err(GateError::Mismatch)
    ));
    assert!(!session.status()?.published);
    drop(session);
    assert!(recovery.take()?.is_none());
    drop(coding);
    check_rebind(&home, &roots, &next).await
}

async fn check_rebind(
    home: &tempfile::TempDir,
    roots: &WorkspaceRoots,
    next: &View,
) -> Result<(), Error> {
    let mut coding = select(roots, true);
    let (writer, model) = local::open(home, &coding)?;
    let mut host = Host::new(roots, writer.binding(), false);
    let turn = read_alias(&coding).turn(&model);
    let (mut session, mut recovery) =
        Managed::bind(writer, &mut coding, &mut host, model, &["read"])?;
    assert!(!session.status()?.published);
    assert!(matches!(
        session.edit(next, Change::Only(&["write"])),
        Err(GateError::Choice(Choice::Stale))
    ));
    let initial = session.status()?.selection;
    let published = session.publish(&initial, &rows())?;
    let peek = session.edit(&published, Change::Only(&["peek"]))?;
    roots.revoke();
    assert!(matches!(
        session.start(&peek, "blocked", "分析", turn, None).await,
        Err(GateError::Run(Failure::Policy))
    ));
    assert!(matches!(
        session.status(),
        Err(GateError::Run(Failure::Policy))
    ));
    drop(session);
    assert!(recovery.take()?.is_none());
    Ok(())
}

async fn replace(accept: bool) -> Result<(), Error> {
    let (home, roots) = local::sample()?;
    let mut coding = select(&roots, true);
    let (writer, model) = local::open(&home, &coding)?;
    let mut host = Host::new(&roots, writer.binding(), accept);
    let script = proposal(&coding);
    let (mut session, mut recovery) =
        Managed::bind(writer, &mut coding, &mut host, model.clone(), &["read"])?;
    let view = select_save(&mut session)?;
    let result = session
        .start(&view, "change", "改为 new", script.turn(&model), None)
        .await?;
    assert!(matches!(result,Start::Finished(r) if r.exit==Exit::Complete));
    drop(session);
    assert!(recovery.take()?.is_none());
    confirm_replacement(&home, &coding, accept)?;
    if accept {
        binding::rebuild(&home, roots, coding)?;
    }
    Ok(())
}

fn select_save(session: &mut Managed<'_>) -> Result<View, GateError> {
    let first = session.status()?.selection;
    let table = session.publish(&first, &rows())?;
    session.edit(&table, Change::Only(&["save"]))
}

fn proposal(coding: &Coding) -> Script {
    Script {
        tools: vec![coding.tools()[2].clone()],
        system: coding.instructions(),
        args: write("save").arguments,
        reply: |failed, text| {
            if failed {
                return (text == "用户拒绝了本次操作").then_some("已拒绝");
            }
            let value: Value = serde_json::from_str(text).ok()?;
            (value["event"] == "Written" && value["method"] == "files.v1").then_some("已写入")
        },
    }
}

fn confirm_replacement(
    home: &tempfile::TempDir,
    coding: &Coding,
    accept: bool,
) -> Result<(), Error> {
    let (log, _) = local::open(home, coding)?;
    let events = log.since(0)?;
    assert!(
        events
            .iter()
            .any(|e| matches!(e.action,Action::Decide{approve,..} if approve==accept))
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e.action, Action::Result { .. }))
            .count(),
        usize::from(accept)
    );
    let work = coding.work(&log);
    let repair = Coding::new(
        loushang::hosting::Workspace::open_files(home.path().join("repo"), vec![file(true)])?,
        plugins(),
    );
    assert!(repair.work(&log).changes.is_empty());
    assert_eq!(work.method, "files.v1");
    assert_eq!(work.check, None);
    assert_eq!(work.baseline, None);
    assert_eq!(
        work.stage,
        if accept { Stage::Changed } else { Stage::Open }
    );
    assert_eq!(
        fs::read_to_string(home.path().join("repo/sum.rs"))?,
        if accept {
            "new\n"
        } else {
            "fn sum() -> u32 { 0 }\n"
        }
    );
    Ok(())
}

#[tokio::test]
async fn explicit_refusal() -> Result<(), Error> {
    replace(false).await
}

#[tokio::test]
async fn detailed_approval_is_not_verification() -> Result<(), Error> {
    replace(true).await
}
