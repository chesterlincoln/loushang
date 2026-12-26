//! 会话内有界同步查询。声明只请求宿主操作，工厂和执行者均由受信产品提供。
//! 不加载外部代码。异步任务、可失败清理和跨会话租约须由各自资源所有者管理。
use super::{
    Handle, Registry,
    assembly::{self, Grant, Plan, Reject},
    manifest::{self, Candidate},
};

/// 在构造前和整组发布前各核验一次当前许可与预算。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Start,
    Commit,
}

/// 受信实现提供的有限分类，不携带路径、正文或凭证。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Fault {
    Unsupported,
    Unavailable,
    InvalidInput,
    Failed,
    /// 先由执行者核实，不自动重试。
    Unknown,
}

/// 区分尚未被受理的请求与已经进入执行的失败。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// 计划或整组许可无效，或宿主在任一阶段拒绝装配。
    Assembly(assembly::Error),
    /// index 指向原计划的输入顺序，从零起算。
    Activation { index: usize, fault: Fault },
    /// 不是本会话当前代的活动句柄。
    Stale,
    /// 本次具体调用未获批准。
    Rejected(Reject),
    /// 已经进入实例，不能推断其内部状态回滚。
    Execution(Fault),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "instance {self:?}")
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Assembly(err) => Some(err),
            _ => None,
        }
    }
}

/// 本次已构造的一个直接依赖。工厂只在构造期间借用其已获准披露的数据。
pub struct Dependency<'a, D: ?Sized> {
    pub candidate: &'a Candidate,
    pub data: &'a D,
}

/// 宿主的逐次核查与实际执行使用同一请求。
#[derive(Clone, Copy)]
pub struct Request<'a> {
    pub name: &'a str,
    pub operation: &'a str,
    pub input: &'a str,
}

/// 由受信产品实现，每包一个实例。方法和析构须有界、同步且不 panic。
/// 不可把工作转交后台，所有资源必须能在析构时完整释放。
pub trait Instance {
    /// 稳定的只读导出，无导出可用 ()。禁止借内部可变性或可复制的授权
    /// 传递写权、执行能力或宿主引用。共享引用本身不能保证这项约束。
    type Data: ?Sized;

    fn data(&self) -> &Self::Data;

    /// 仅在本次调用核准后进入。实现负责限制结果长度。
    fn invoke(&mut self, request: Request<'_>) -> Result<String, Fault>;
}

struct Entry<I> {
    index: usize,
    instance: I,
}

// 与注册表中的同代 selected 共用输入下标。按构造顺序存放，不能按输入顺序释放。
struct Group<I>(Vec<Entry<I>>);

impl<I> Drop for Group<I> {
    fn drop(&mut self) {
        while let Some(entry) = self.0.pop() {
            drop(entry);
        }
    }
}

impl<I: Instance> Group<I> {
    fn build(
        publication: &assembly::Publication<'_>,
        mut activate: impl FnMut(&Candidate, &[Dependency<'_, I::Data>]) -> Result<I, Fault>,
    ) -> Result<Self, Error> {
        let selected = publication.selected();
        let mut group = Self(Vec::with_capacity(selected.len()));
        for &index in publication.order() {
            let candidate = &selected[index];
            let mut dependencies = Vec::with_capacity(candidate.dependencies().len());
            for id in candidate.dependencies() {
                let entry = group
                    .0
                    .iter()
                    .find(|entry| &selected[entry.index].revision().id == id)
                    .ok_or(Error::Assembly(assembly::Error::Stale))?;
                dependencies.push(Dependency {
                    candidate: &selected[entry.index],
                    data: entry.instance.data(),
                });
            }
            let instance = activate(candidate, &dependencies)
                .map_err(|fault| Error::Activation { index, fault })?;
            group.0.push(Entry { index, instance });
        }
        Ok(group)
    }
}

/// 一个会话、目标和写者独占。外层负责认证、关联原始请求、去重及控制权转移。
/// 写权与策略变化须和每次操作串行化至返回。不要交给声明提供方或客户端。
pub struct Runtime<I> {
    registry: Registry,
    active: Group<I>,
}

impl<I: Instance> Runtime<I> {
    /// 创建空宿主，明确本产品允许请求的操作名。不会自动启用任何声明。
    pub fn new(operations: &[&str]) -> Result<Self, super::Error> {
        Ok(Self {
            registry: Registry::new(operations)?,
            active: Group(Vec::new()),
        })
    }

    // 资源目录直接使用本运行时提交的整组代次。
    pub(super) fn generation(&self) -> &str {
        self.registry.generation()
    }

    /// 按输入顺序借阅全部活动候选。描述文字须视为不可信输入。
    pub fn composition(&self) -> &[Candidate] {
        self.registry.composition().unwrap_or_default()
    }

    // 混合资源装配须先证明显式包能独立成组，不能用追加的原生项补齐依赖。
    pub(super) fn preflight(&self, candidates: &[Candidate]) -> Result<(), manifest::Error> {
        self.registry.preview(candidates).map(|_| ())
    }

    /// 输入包括所有保留项及依赖。限制并存计划数量和期限，保留下标对应的来源。
    pub fn prepare(&self, candidates: Vec<Candidate>) -> Result<Plan, manifest::Error> {
        self.registry.prepare(candidates)
    }

    /// 在原请求发出前绑定，迟到的调用不能按名称重新获取句柄。
    pub fn bind(&self, name: &str) -> Result<Handle, super::Error> {
        self.registry.bind(name)
    }

    /// 整组重建，空组表示获批的卸载。失败保留原组，重试须重新准备并授权。
    /// 撤权应先停收，再直接调用 [Self::revoke]。
    ///
    /// 宿主关联本计划的原回答、主体、工厂版本与策略，直到返回都须串行化。
    /// check 对拓扑顺序的完整候选执行两次无副作用的准入核查，覆盖来源、范围、
    /// 依赖数据披露、期限、取消及新旧并存的峰值预算。同步回调不可抢占。
    ///
    /// activate 按拓扑顺序构造每个实例，直接依赖按声明顺序传入。工厂不得提前
    /// 发布或产生不可逆副作用，失败须自行清理未移交的资源。宿主逆序回收已移交项。
    pub fn replace(
        &mut self,
        plan: Plan,
        grants: Vec<Grant>,
        mut check: impl FnMut(Phase, &[&Candidate]) -> Result<(), Reject>,
        activate: impl FnMut(&Candidate, &[Dependency<'_, I::Data>]) -> Result<I, Fault>,
    ) -> Result<(), Error> {
        let publication = self.registry.stage(plan, grants).map_err(Error::Assembly)?;
        let ordered = publication.ordered();
        let mut verify = |phase| {
            check(phase, &ordered).map_err(|why| Error::Assembly(assembly::Error::Rejected(why)))
        };
        verify(Phase::Start)?;
        let next = Group::build(&publication, activate)?;
        verify(Phase::Commit)?;

        // 原表与实例在此独占切换，期间不调用使用者代码。切换完成后才析构旧实例。
        publication.commit();
        drop(std::mem::replace(&mut self.active, next));
        Ok(())
    }

    /// 每次先验证原句柄，再核查实际作用域、对象与输入。仅获准后同步执行一次。
    /// 由外层限制输入和结果、处理不可信正文、核实未知结果，不自动重试。
    pub fn invoke(
        &mut self,
        handle: &Handle,
        input: &str,
        allow: impl FnOnce(&Candidate, Request<'_>) -> Result<(), Reject>,
    ) -> Result<String, Error> {
        let operation = self.registry.resolve(handle).map_err(|_| Error::Stale)?;
        let selected = self.registry.composition().ok_or(Error::Stale)?;
        let entry = self
            .active
            .0
            .iter_mut()
            .find(|entry| selected[entry.index].revision() == &handle.revision)
            .ok_or(Error::Stale)?;
        let request = Request {
            name: &handle.name,
            operation,
            input,
        };
        allow(&selected[entry.index], request).map_err(Error::Rejected)?;
        entry.instance.invoke(request).map_err(Error::Execution)
    }

    /// 无需新的计划或许可，作废所有计划与句柄，返回前逆序释放全部实例。可重复。
    pub fn revoke(&mut self) {
        self.registry.revoke_all();
        self.active = Group(Vec::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    struct Counter;

    impl Instance for Counter {
        type Data = ();

        fn data(&self) -> &Self::Data {
            &()
        }

        fn invoke(&mut self, _: Request<'_>) -> Result<String, Fault> {
            Ok(String::new())
        }
    }

    #[test]
    fn rollback_drops_only_staging_references_and_revoke_drops_current_snapshots() {
        const RAW: &[u8] = br#"{"version":1,"id":"a","capabilities":[{"name":"query","operation":"read","description":"test"}]}"#;
        let approved = Candidate::builtin("test", RAW).unwrap();
        let mut host = Runtime::<Counter>::new(&["read"]).unwrap();
        let prepare = |host: &Runtime<Counter>| {
            let candidate = Candidate::builtin("test", RAW).unwrap();
            let weak = Arc::downgrade(&candidate.data);
            let plan = host.prepare(vec![candidate]).unwrap();
            let grant = plan
                .grant(approved.source(), approved.revision(), &["read"])
                .unwrap();
            (plan, vec![grant], weak)
        };

        let (plan, grants, live) = prepare(&host);
        host.replace(plan, grants, |_, _| Ok(()), |_, _| Ok(Counter))
            .unwrap();
        let old_handle = host.bind("query").unwrap();
        let (plan, grants, staged) = prepare(&host);
        let outcome = host.replace(
            plan,
            grants,
            |phase, _| match phase {
                Phase::Start => Ok(()),
                Phase::Commit => {
                    assert!(live.upgrade().is_some() && staged.upgrade().is_some());
                    Err(Reject::Cancelled)
                }
            },
            |_, _| Ok(Counter),
        );
        assert_eq!(
            outcome,
            Err(Error::Assembly(assembly::Error::Rejected(
                Reject::Cancelled
            )))
        );
        assert!(staged.upgrade().is_none());
        assert!(live.upgrade().is_some());
        host.revoke();
        assert!(live.upgrade().is_none());
        assert!(host.registry.composition().unwrap().is_empty());
        assert_eq!(host.registry.install(""), Err(super::super::Error::Denied));
        assert_eq!(
            host.invoke(&old_handle, "", |_, _| panic!()),
            Err(Error::Stale)
        );
    }
}
