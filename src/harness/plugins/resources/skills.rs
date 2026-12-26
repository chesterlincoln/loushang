//! 已授权的 Skill 专用根和显式文本包，共用一个选择和读取入口。
//! 宿主负责授权根、限制并存计划、串行化写者与策略变更，防止扫描时并发修改。
//! Library 接收明示根。roots::Layout 从受信会话推导待审位置。参见 examples/plugin_skill_roots.rs。
//! 两者都不解释脚本或授权模型输入。
mod fingerprint;
pub mod roots;
mod scan;
mod selection;
#[cfg(test)]
mod tests;
use super::super::{
    self as plugins, Revision,
    assembly::{self, Grant, Reject},
    instances::{self, Phase},
    manifest::{self, Source},
};
use super::{Action, Catalog, Kind, Package, Staging};
use std::path::Path;

const MAX_ROOTS: usize = 64;
const MAX_ROOT_PATH_BYTES: usize = 4095;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
/// 优先级从高到低。Project 的值是宿主确认的祖先距离。
pub enum Rank {
    Temporary,
    Project(u16),
    User,
}
#[derive(Clone, Copy)]
/// 已获准的绝对路径。每次发现至多 64 个互不重叠的专用根。
pub struct Root<'a> {
    pub path: &'a Path,
    pub rank: Rank,
    pub required: bool,
}
#[derive(Clone, Copy, Debug)]
/// 深度按根计算，其余上限由所有根共享。默认值也是除深度外的最大值。
pub struct Policy {
    pub depth: usize,
    pub entries: usize,
    pub bytes: usize,
    pub matches: usize,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            depth: 6,
            entries: 4096,
            bytes: 8 * 1024 * 1024,
            matches: 65536,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    Entries,
    Bytes,
    Matches,
    Rules,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// 单根结果。可选根不存在仍算完整，超额根及尚未访问的根不交付候选。
pub enum Coverage {
    Complete,
    Absent,
    Incomplete(Limit),
    Skipped,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Cancelled,
    Denied,
    Deadline,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Path,
    Io(std::io::ErrorKind),
    Changed,
    Unsafe,
    Invalid,
    Missing,
    Duplicate,
}
#[derive(Debug, PartialEq, Eq)]
/// 发现失败。下标从零开始，不携带路径、正文或系统错误原文。
pub enum Error {
    Configuration,
    Root(usize, Fault),
    Stopped(Stop),
    Incomplete { index: usize, limit: Limit },
    Conflict,
    Manifest(manifest::Error),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "skills {self:?}")
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        if let Self::Manifest(e) = self {
            Some(e)
        } else {
            None
        }
    }
}
/// 按传入顺序记录检查结果。key 是本版内的根标识，不能作权限证明。
pub struct Observation {
    pub key: String,
    pub rank: Rank,
    pub required: bool,
    pub coverage: Coverage,
}
/// 根下标和相对路径仅用于原生来源。admit 为真才需要装配许可。
pub struct Origin {
    pub source: Source,
    pub revision: Revision,
    pub dependencies: Vec<String>,
    pub root: Option<usize>,
    pub relative: Option<String>,
    pub admit: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Selected,
    Shadowed,
    Suppressed,
    Conflict,
}
/// owner 指向 Report.sources。digest 覆盖规范化后的 UTF-8 正文。
pub struct Entry {
    pub owner: usize,
    pub name: String,
    pub kind: Kind,
    pub description: String,
    pub manual_only: bool,
    pub bytes: usize,
    pub digest: String,
    pub state: State,
    route: String,
}
/// 仅向获准主体展示相关元数据。fingerprint 只比较本版选择，不证明当前磁盘状态。
pub struct Report {
    pub fingerprint: String,
    pub policy: Policy,
    pub roots: Vec<Observation>,
    pub complete: bool,
    pub barrier: Option<Rank>,
    pub entries_seen: usize,
    pub bytes_seen: usize,
    pub matches_seen: usize,
    pub depth_boundaries: usize,
    pub sources: Vec<Origin>,
    pub entries: Vec<Entry>,
}
/// 一次完整发现的冻结结果。放弃时释放，重试必须重新发现及审批。
pub struct Plan {
    inner: super::Plan,
    report: Report,
}
impl Plan {
    pub fn report(&self) -> &Report {
        &self.report
    }
    /// 在独立批准本报告后，为每个需装配来源核对精确修订和类型，不能作为读取权。
    pub fn grant(
        &self,
        source: &Source,
        revision: &Revision,
        kinds: &[Kind],
    ) -> Result<Grant, assembly::Error> {
        self.inner.grant(source, revision, kinds)
    }
}
/// 单一会话、工作区、产品、目标和写者独占。不得将其交给声明方或客户端。
pub struct Library {
    catalog: Catalog,
    active: Option<Report>,
    published: bool,
}
/// 绑定一代的选择。没有读取权，也不持有正文。
pub struct Ticket {
    inner: super::Ticket,
    index: usize,
}
#[derive(Clone, Copy)]
/// 须据实际来源、条目、动作与当前代核准本次读取。
pub struct Request<'a> {
    pub fingerprint: &'a str,
    pub generation: &'a str,
    pub entry: &'a Entry,
    pub origin: &'a Origin,
    pub action: Action,
}
/// 回执和已经验证的文本。预览不得转作输入，复制出的副本由宿主治理。
pub struct Loaded<'a> {
    inner: super::Loaded<'a>,
    fingerprint: &'a str,
    entry: &'a Entry,
    origin: &'a Origin,
}
impl<'a> Loaded<'a> {
    pub fn request(&self) -> Request<'a> {
        let r = self.inner.request();
        Request {
            generation: r.generation,
            fingerprint: self.fingerprint,
            action: r.action,
            entry: self.entry,
            origin: self.origin,
        }
    }
    pub fn text(&self) -> &str {
        self.inner.text()
    }
}

struct Found {
    bytes: Vec<u8>,
    text: String,
}
impl Library {
    pub fn new() -> Result<Self, plugins::Error> {
        Ok(Self {
            catalog: Catalog::new()?,
            active: None,
            published: false,
        })
    }
    pub fn report(&self) -> Option<&Report> {
        self.active.as_ref()
    }
    pub fn generation(&self) -> &str {
        self.catalog.generation()
    }
    /// 广度优先发现。第一次发布允许可选根超额并压制同级及更低 Skill。
    /// 后续刷新不完整均拒绝。poll 协作检查时限、取消和授权，不能抢占系统调用。
    pub fn discover(
        &self,
        roots: &[Root<'_>],
        packages: Vec<Package>,
        policy: Policy,
        mut poll: impl FnMut() -> Result<(), Stop>,
    ) -> Result<Plan, Error> {
        let mut stage = Staging::packages(packages).map_err(Error::Manifest)?;
        let (mut report, found) = scan::run(roots, policy, self.published, &mut poll)?;
        // 保留显式包的原下标和依赖诊断，不让私有路由遮盖包间错误。
        self.catalog
            .runtime
            .preflight(&stage.candidates)
            .map_err(Error::Manifest)?;
        report.add_packages(&stage.selected);
        report.select()?;
        // 扫描产生的文件与报告的原生前缀一一对应，显式项只在其后追加。
        for (e, file) in report.entries.iter().zip(found) {
            if e.state != State::Selected {
                continue;
            }
            if stage.candidates.len() == plugins::MAX_PACKAGES {
                return Err(Error::Manifest(manifest::Error::PackageLimit));
            }
            let source = &mut report.sources[e.owner];
            source.admit = true;
            stage.push(selection::project(source, e, file)?);
        }
        report.fingerprint = fingerprint::selection(&report);
        let inner = stage.finish(&self.catalog).map_err(Error::Manifest)?;
        poll().map_err(Error::Stopped)?;
        Ok(Plan { inner, report })
    }
    /// 构造前与提交前核对完整报告。失败保留原组，成功后此前票据和计划失效。
    pub fn replace(
        &mut self,
        plan: Plan,
        grants: Vec<Grant>,
        mut check: impl FnMut(Phase, &Report) -> Result<(), Reject>,
    ) -> Result<(), instances::Error> {
        self.catalog
            .replace(plan.inner, grants, |phase, _| check(phase, &plan.report))?;
        self.active = Some(plan.report);
        self.published = true;
        Ok(())
    }
    /// 在呈现时仅对 Selected 行调用。按种类及名称定位胜者，迟到请求不能重绑。
    pub fn bind(&self, kind: Kind, name: &str) -> Result<Ticket, plugins::Error> {
        let r = self.report().ok_or(plugins::Error::Inactive)?;
        let (index, e) = r
            .entries
            .iter()
            .enumerate()
            .find(|(_, e)| e.kind == kind && e.name == name && e.state == State::Selected)
            .ok_or(plugins::Error::Inactive)?;
        Ok(Ticket {
            inner: self.catalog.bind(kind, &e.route)?,
            index,
        })
    }
    /// 使用原票据。确认当前代及实际路由后调用 allow，只核准请求指定的用途。
    pub fn load(
        &mut self,
        t: &Ticket,
        action: Action,
        allow: impl FnOnce(Request<'_>) -> Result<(), Reject>,
    ) -> Result<Loaded<'_>, instances::Error> {
        let r = self.active.as_ref().ok_or(instances::Error::Stale)?;
        let entry = r.entries.get(t.index).ok_or(instances::Error::Stale)?;
        let origin = &r.sources[entry.owner];
        let inner = self.catalog.load(&t.inner, action, |route| {
            if entry.state != State::Selected
                || route.item.name != entry.route
                || route.item.kind != entry.kind
                || route.item.bytes != entry.bytes
                || route.item.digest != entry.digest
                || route.package.source != origin.source
                || route.package.revision != origin.revision
            {
                return Err(Reject::Product);
            }
            allow(Request {
                generation: route.generation,
                fingerprint: &r.fingerprint,
                entry,
                origin,
                action: route.action,
            })
        })?;
        Ok(Loaded {
            inner,
            fingerprint: &r.fingerprint,
            entry,
            origin,
        })
    }
    /// 停收后撤销全部计划和票据。不会恢复初次发布时的不完整根特权。
    pub fn revoke(&mut self) {
        self.catalog.revoke();
        self.active = None;
    }
}
