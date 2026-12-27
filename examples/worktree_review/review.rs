//! 只在 project::fixture 创建的仓库模拟审批。无产品会话、重试或撤销。
use crate::project::{A, FILES, NOTES, Result};
use loushang::hosting::{
    Cancellation, Command, Effect, Error, Grant, Operation, Plan, Workspace,
    discovery::{Discovery, Found, Query, Report},
    edit::{Replacement, Source},
    git::{Attribution, GitDiff, GitSnapshot, InspectError},
};
use sha2::{Digest, Sha256};
use std::{path::Path, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Rejected,
    Approved,
    Executing,
    Written,
}

#[derive(Default)]
pub struct Step {
    pub started: bool,
    pub receipt: Option<std::result::Result<Effect, Error>>,
    pub observed: Option<GitDiff>,
    pub approval: Option<String>,
    pub stop: Option<InspectError>,
}

impl Step {
    pub fn description(&self) -> &'static str {
        if self.confirmed() {
            "当时写入与观察相符"
        } else if !self.started {
            "未执行"
        } else {
            match &self.receipt {
                None => "未进入执行",
                Some(Ok(Effect::Written { .. })) => "已收到写入成功回执，复核未通过",
                Some(Err(Error::Unknown)) => "执行结果未知，须核实副作用，不能自动重试",
                Some(_) => "执行出错或回执类型异常，须核实副作用",
            }
        }
    }

    pub fn confirmed(&self) -> bool {
        self.stop.is_none()
            && matches!(self.receipt, Some(Ok(Effect::Written { .. })))
            && self.observed.is_some()
    }
}

pub struct History {
    pub initial: GitSnapshot,
    pub steps: [Step; 3],
}

pub fn unchanged(before: &GitSnapshot, now: &GitSnapshot) -> bool {
    before == now
}

fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text))
}

fn agrees(snapshot: &GitSnapshot, path: &str, expected: &str) -> bool {
    snapshot
        .statuses()
        .any(|r| r.path == path && r.digest == expected)
}

fn target_only(d: &GitDiff, path: &str) -> bool {
    if d.head_changed || d.index_bytes_changed {
        return false;
    }
    d.paths.iter().all(|r| {
        if r.path == path {
            r.working_entry_changed && r.attribution == Attribution::MatchesWrite
        } else {
            !r.working_entry_changed
        }
    })
}

struct Trial<'a> {
    root: &'a Path,
    search: Discovery,
    workspace: Workspace,
    cancel: Cancellation,
    // 仅在合成项目中观察时序、注入独立干预。
    notify: &'a mut dyn FnMut(&'static str, Event, &Cancellation),
}

struct Request {
    plan: Plan,
    expected: Effect,
}

impl Trial<'_> {
    fn capture(&self) -> std::result::Result<GitSnapshot, InspectError> {
        GitSnapshot::capture(self.root, &self.workspace, &self.cancel)
    }

    fn source(
        &self,
        path: &str,
        file: &Found,
        base: &GitSnapshot,
    ) -> std::result::Result<Source, Error> {
        let source = self.workspace.edit_source(path, &self.cancel)?;
        if self.search.read(file, &self.cancel)? != source.text()
            || !agrees(base, path, &digest(source.text()))
        {
            return Err(Error::Conflict);
        }
        Ok(source)
    }

    fn prepare(
        &mut self,
        path: &'static str,
        file: &Found,
        base: &GitSnapshot,
    ) -> std::result::Result<Request, Error> {
        let source = self.source(path, file, base)?;
        let before = digest(source.text());
        let [hit] = file.locations() else {
            return Err(Error::Conflict);
        };
        let plan_for = |text| {
            self.workspace.plan_edit(
                &source,
                &[Replacement {
                    byte: hit.byte,
                    expected: "price=10",
                    text,
                }],
                &self.cancel,
            )
        };
        if path == A {
            let rejected = plan_for("price=11")?;
            println!("模拟拒绝，未执行\n{}", rejected.preview());
            drop(rejected);
            (self.notify)(path, Event::Rejected, &self.cancel);
        }
        let plan = plan_for("price=12")?;
        let output = source.text().replacen("price=10", "price=12", 1);
        if plan.fingerprint() != base.workspace_fingerprint()
            || !matches!(plan.operation(), Operation::Write { path: p, text } if p == path && *text == output)
        {
            return Err(Error::Conflict);
        }
        let expected = Effect::Written {
            before,
            after: digest(&output),
            diff: plan.preview().into(),
        };
        println!(
            "合成仓库单项模拟批准 {}\n{}",
            plan.version(),
            plan.preview()
        );
        (self.notify)(path, Event::Approved, &self.cancel);
        Ok(Request { plan, expected })
    }

    async fn apply(
        &mut self,
        path: &'static str,
        file: &Found,
        base: &GitSnapshot,
        step: &mut Step,
    ) -> std::result::Result<GitSnapshot, InspectError> {
        step.started = true;
        let request = self.prepare(path, file, base)?;
        step.approval = Some(request.plan.version().to_owned());
        // 计划指纹不包含 HEAD 或索引。审批后重新核对整个基准。
        let now = self.capture()?;
        if !unchanged(base, &now) {
            step.observed = Some(base.compare(&now)?);
            return Err(InspectError::Changed);
        }
        (self.notify)(path, Event::Executing, &self.cancel);
        // 先保留执行回执。取消或观察失败均不能抹去已经发生的写入。
        step.receipt = Some(self.workspace.execute(request.plan, &self.cancel).await);
        self.observe(path, base, step, request.expected)
    }

    fn observe(
        &mut self,
        path: &'static str,
        base: &GitSnapshot,
        step: &mut Step,
        expected: Effect,
    ) -> std::result::Result<GitSnapshot, InspectError> {
        let effect = match step.receipt.as_ref() {
            Some(Ok(e)) => e,
            Some(Err(e)) => return Err((*e).into()),
            None => return Err(InspectError::Invalid),
        };
        let Effect::Written { after, .. } = effect else {
            return Err(InspectError::Invalid);
        };
        (self.notify)(path, Event::Written, &self.cancel);
        let current = self.capture()?;
        let diff = base.compare(&current)?;
        let ok = *effect == expected && agrees(&current, path, after) && target_only(&diff, path);
        step.observed = Some(diff);
        if !ok {
            return Err(InspectError::Changed);
        }
        Ok(current)
    }
}

fn open(root: &Path) -> Result<Workspace> {
    let grants = FILES
        .into_iter()
        .chain([NOTES])
        .map(|path| Grant {
            path: path.into(),
            writable: path != NOTES,
        })
        .collect();
    Ok(Workspace::open(
        root,
        grants,
        Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: Duration::from_secs(1),
        },
    )?)
}

fn locate(root: &Path, cancel: &Cancellation) -> Result<(Discovery, Report)> {
    let search = Discovery::open(root, "src", &["txt"])?;
    let hits = search.inspect(Query::Literal("price=10"), cancel)?;
    if hits.has_omissions() || hits.files().iter().map(Found::path).ne(FILES) {
        return Err("请核实搜索范围和匹配清单，未执行编辑".into());
    }
    Ok((search, hits))
}

pub async fn run(
    dir: &tempfile::TempDir,
    mut notify: impl FnMut(&'static str, Event, &Cancellation),
) -> Result<History> {
    let root = dir.path().canonicalize()?;
    let cancel = Cancellation::new();
    let (search, hits) = locate(&root, &cancel)?;
    // 宿主另行准入上述清单、只读草稿和 Git 元数据。
    let mut trial = Trial {
        root: &root,
        search,
        workspace: open(&root)?,
        cancel,
        notify: &mut notify,
    };
    let initial = trial.capture()?;
    let mut steps: [Step; 3] = Default::default();
    let mut last = None;
    for ((step, path), found) in steps.iter_mut().zip(FILES).zip(hits.files()) {
        // 最近写入的见证只保留一份，在下一项覆盖它之前完成复核。
        let previous = last.as_ref().unwrap_or(&initial);
        match trial.apply(path, found, previous, step).await {
            Ok(snapshot) => last = Some(snapshot),
            Err(reason) => {
                step.stop = Some(reason);
                break;
            }
        }
    }
    Ok(History { initial, steps })
}
