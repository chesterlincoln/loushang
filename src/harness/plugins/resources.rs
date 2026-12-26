//! 有界文本包。受信宿主显式选取并批准整组，每次读取再按实际用途授权。
//! 本模块不展开模板、运行命令或发送模型请求。说明和正文都须视作不可信输入。
mod package;
pub mod skills;
#[cfg(test)]
mod tests;

pub use package::Package;

use super::{
    Handle, MAX_PACKAGES, Revision,
    assembly::{self, Grant, Reject},
    instances::{self, Fault, Instance, Phase, Runtime},
    manifest::{self, Source},
};
use package::{Body, digest};
use std::sync::Arc;

/// 两种资源共用同一个名称空间。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Prompt,
    Skill,
}

impl Kind {
    fn operation(self) -> &'static str {
        match self {
            Self::Prompt => "prompt",
            Self::Skill => "skill",
        }
    }
}

/// 读取用途。不得将预览副本用作输入。实际发送另需批准。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Preview,
    PrepareInput,
}

/// 仅含元数据，按包内原顺序列出。来源和摘要不能证明信任。
pub struct Info {
    pub source: Source,
    /// 包 ID 及完整原件的 SHA-256。
    pub revision: Revision,
    pub dependencies: Vec<String>,
    pub items: Vec<Item>,
}

pub struct Item {
    pub name: String,
    pub description: String,
    pub kind: Kind,
    /// 解码后正文的 UTF-8 字节数。
    pub bytes: usize,
    /// 同一正文的 SHA-256，小写十六进制。
    pub digest: String,
}

/// 宿主据此检查当前请求，不接受外部提供的同形字段作为授权或来源证明。
#[derive(Clone, Copy)]
pub struct Request<'a> {
    pub generation: &'a str,
    pub package: &'a Info,
    pub item: &'a Item,
    pub action: Action,
}

/// 仅在验证正文长度和摘要后返回。复制出去的文本由宿主管理。
pub struct Loaded<'a> {
    request: Request<'a>,
    text: String,
}

impl<'a> Loaded<'a> {
    pub fn request(&self) -> Request<'a> {
        self.request
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

// 受信的只读实例不向依赖者导出正文。操作映射和调用参数均来自私有路由。
struct Reader(Arc<[Body]>);

impl Instance for Reader {
    type Data = ();

    fn data(&self) -> &() {
        &()
    }

    fn invoke(&mut self, route: instances::Request<'_>) -> Result<String, Fault> {
        self.0
            .iter()
            .find(|body| body.name == route.name && body.kind.operation() == route.operation)
            .map(|body| body.text.clone())
            .ok_or(Fault::Failed)
    }
}

/// 一次完整的替换尝试。保留项也要重新核准。销毁计划释放其冻结内容。
pub struct Plan {
    inner: assembly::Plan,
    selected: Vec<Info>,
    // 与 selected 下标相同，构造时按依赖顺序移交，绝不按名称重读文件。
    bodies: Vec<Option<Arc<[Body]>>>,
}

impl Plan {
    pub fn selected(&self) -> &[Info] {
        &self.selected
    }

    /// 在本次计划的独立批准后，逐包传入核准的来源、修订和精确去重种类。
    pub fn grant(
        &self,
        source: &Source,
        revision: &Revision,
        kinds: &[Kind],
    ) -> Result<Grant, assembly::Error> {
        let ops = match kinds {
            [one] => &[one.operation()][..],
            [one, two] => &[one.operation(), two.operation()][..],
            _ => return Err(assembly::Error::Denied),
        };
        self.inner.grant(source, revision, ops)
    }
}

/// 一个产品、工作区、目标、会话及写者独占。宿主认证主体，保存原选择与审批，
/// 将写者、策略变化和调用串行化至返回，限制同时持有的计划、票据和副本。
pub struct Catalog {
    runtime: Runtime<Reader>,
    active: Vec<Info>,
}

/// 仅引用捕获时的一代。可重复提交读取请求，本身没有读取权限。
pub struct Ticket {
    handle: Handle,
    generation: String,
    kind: Kind,
}

// 三列始终按输入顺序一起追加。预检只借用冻结候选，不复制正文或建立第二个目录。
#[derive(Default)]
struct Staging {
    selected: Vec<Info>,
    bodies: Vec<Option<Arc<[Body]>>>,
    candidates: Vec<manifest::Candidate>,
}

impl Staging {
    fn packages(packages: Vec<Package>) -> Result<Self, manifest::Error> {
        if packages.len() > MAX_PACKAGES {
            return Err(manifest::Error::PackageLimit);
        }
        let mut stage = Self::default();
        for package in packages {
            stage.push(package);
        }
        Ok(stage)
    }

    fn push(&mut self, p: Package) {
        self.selected.push(p.info);
        self.candidates.push(p.candidate);
        self.bodies.push(Some(p.bodies));
    }

    fn finish(self, catalog: &Catalog) -> Result<Plan, manifest::Error> {
        Ok(Plan {
            inner: catalog.runtime.prepare(self.candidates)?,
            selected: self.selected,
            bodies: self.bodies,
        })
    }
}

impl Catalog {
    pub fn new() -> Result<Self, super::Error> {
        Ok(Self {
            runtime: Runtime::new(&[Kind::Prompt.operation(), Kind::Skill.operation()])?,
            active: vec![],
        })
    }

    /// 当前整组的不透明标识，仅可比较是否相同。
    pub fn generation(&self) -> &str {
        self.runtime.generation()
    }

    /// 原输入顺序的当前组。仅向获准查看元数据的主体披露对应条目。
    pub fn list(&self) -> &[Info] {
        &self.active
    }

    /// 预检全部目标包，包括保留项和依赖。保留输入下标映射以便定位错误。
    pub fn prepare(&self, packages: Vec<Package>) -> Result<Plan, manifest::Error> {
        Staging::packages(packages)?.finish(self)
    }

    /// 构造前和提交前按原输入顺序检查完整组。检查须有界、无副作用，核对身份、
    /// 策略、来源、预算和取消。失败保旧，重试另行准备。批准空组即卸载全部。
    pub fn replace(
        &mut self,
        plan: Plan,
        grants: Vec<Grant>,
        mut check: impl FnMut(Phase, &[Info]) -> Result<(), Reject>,
    ) -> Result<(), instances::Error> {
        let Plan {
            inner,
            selected,
            mut bodies,
        } = plan;
        self.runtime.replace(
            inner,
            grants,
            |phase, _| check(phase, &selected),
            |candidate, _| {
                let index = selected
                    .iter()
                    .position(|p| {
                        &p.revision == candidate.revision() && &p.source == candidate.source()
                    })
                    .ok_or(Fault::Failed)?;
                bodies[index].take().map(Reader).ok_or(Fault::Failed)
            },
        )?;
        // 代次只由 Runtime 提交。在本次独占借用内同步元数据，没有后置回调或失败点。
        self.active = selected;
        Ok(())
    }

    /// 在呈现选择时捕获原代，不能给迟到的名称重绑当前代。
    pub fn bind(&self, kind: Kind, name: &str) -> Result<Ticket, super::Error> {
        if !self
            .active
            .iter()
            .any(|p| p.items.iter().any(|i| i.name == name && i.kind == kind))
        {
            return Err(super::Error::Inactive);
        }
        Ok(Ticket {
            handle: self.runtime.bind(name)?,
            generation: self.generation().to_owned(),
            kind,
        })
    }

    /// 原代仍活动才调用 allow。逐次核准真实来源、修订、用途、请求范围和预算。
    /// 拒绝不进入查询，失败不交付正文。已获准的预览不能转作模型输入。
    pub fn load(
        &mut self,
        ticket: &Ticket,
        action: Action,
        allow: impl FnOnce(Request<'_>) -> Result<(), Reject>,
    ) -> Result<Loaded<'_>, instances::Error> {
        if ticket.generation != self.generation() {
            return Err(instances::Error::Stale);
        }
        let handle = &ticket.handle;
        let package = self
            .active
            .iter()
            .find(|p| p.revision == handle.revision)
            .ok_or(instances::Error::Stale)?;
        let item = package
            .items
            .iter()
            .find(|i| i.name == handle.name && i.kind == ticket.kind)
            .ok_or(instances::Error::Stale)?;
        let text = self.runtime.invoke(handle, "", |candidate, route| {
            if candidate.source() != &package.source
                || route.name != item.name
                || route.operation != item.kind.operation()
            {
                return Err(Reject::Product);
            }
            allow(Request {
                generation: &ticket.generation,
                package,
                item,
                action,
            })
        })?;
        if text.len() != item.bytes || digest(&text) != item.digest {
            return Err(instances::Error::Execution(Fault::Failed));
        }
        let request = Request {
            generation: self.runtime.generation(),
            package,
            item,
            action,
        };
        Ok(Loaded { request, text })
    }

    /// 停止接收旧请求后直接撤销。作废未决计划和票据，释放实例。重复调用安全。
    pub fn revoke(&mut self) {
        self.runtime.revoke();
        self.active.clear();
    }
}
