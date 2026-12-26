//! 一次性替换整个声明集。仅供受信宿主管理会话，执行仍须逐次授权。
use super::{
    Installed, Registry, Revision,
    manifest::{self, Candidate, Source},
    valid,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reject {
    /// 当前主体、来源、授权或产品规则不接受整组。
    Product,
    /// 完整组合超出宿主预算。
    Budget,
    /// 提交前已取消。
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// 另一会话的计划或准备时的基准已失效。
    Stale,
    /// 来源、修订或授权范围不匹配，或整组许可不完整。
    Denied,
    /// 宿主在装配检查中拒绝。声明发布在提交前检查，实例换代在构造前和提交前都可能被拒绝。
    Rejected(Reject),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "assembly {self:?}")
    }
}

impl std::error::Error for Error {}

/// 一次完整替换请求，仅供受信宿主处理。丢弃计划会释放它持有的候选。
pub struct Plan {
    epoch: String,
    attempt: Arc<()>,
    selected: Vec<Candidate>,
    replaced: Vec<(Revision, bool)>,
}

/// 同一计划内一个包的精确许可。不能跨尝试移用，也不授权具体工具调用。
pub struct Grant {
    attempt: Arc<()>,
    index: usize,
}

impl Plan {
    /// 输入顺序的冻结候选。向有权的用户展示来源，不记录声明正文。
    pub fn selected(&self) -> &[Candidate] {
        &self.selected
    }

    /// 发布会替换的全部注册，按 ID 排序。布尔值表示准备时该项是否已启用。
    pub fn replaced(&self) -> &[(Revision, bool)] {
        &self.replaced
    }

    /// 仅在受信宿主已经核准本计划后签发，须核对独立批准的来源、修订与操作名。
    /// 对每个包分别调用，操作集合不得重复、遗漏或额外扩张。不能从旧回答重签。
    pub fn grant(
        &self,
        source: &Source,
        revision: &Revision,
        operations: &[&str],
    ) -> Result<Grant, Error> {
        let index = self
            .selected
            .iter()
            .position(|c| c.source() == source && c.revision() == revision)
            .ok_or(Error::Denied)?;
        let requested = self.selected[index].contributions();
        if operations.len() > requested.len() || !operations.iter().all(|op| valid(op)) {
            return Err(Error::Denied);
        }
        let supplied: BTreeSet<_> = operations.iter().copied().collect();
        if supplied.len() != operations.len()
            || supplied != requested.iter().map(|c| c.operation.as_str()).collect()
        {
            return Err(Error::Denied);
        }
        Ok(Grant {
            attempt: Arc::clone(&self.attempt),
            index,
        })
    }
}

// 在同一独占借用中暂存并提交。放弃本对象只释放新组，原表原封不动。
pub(super) struct Publication<'a> {
    registry: &'a mut Registry,
    installed: BTreeMap<String, Installed>,
    selected: Vec<Candidate>,
    order: Vec<usize>,
    epoch: String,
}

impl Publication<'_> {
    pub(super) fn selected(&self) -> &[Candidate] {
        &self.selected
    }

    pub(super) fn order(&self) -> &[usize] {
        &self.order
    }

    pub(super) fn ordered(&self) -> Vec<&Candidate> {
        self.order.iter().map(|&i| &self.selected[i]).collect()
    }

    pub(super) fn commit(self) {
        self.registry.installed = self.installed;
        self.registry.selected = Some(self.selected);
        self.registry.epoch = self.epoch;
    }
}

impl Registry {
    /// 当前注册表的不透明基准。成功的注册变更及显式撤销待审计划会更新此值。
    pub fn generation(&self) -> &str {
        &self.epoch
    }

    /// 使全部待审计划失效。已发布路由保持可用，执行撤权另由宿主负责。
    pub fn invalidate_plans(&mut self) {
        self.epoch = Uuid::new_v4().to_string();
    }

    /// 返回最近成功整组发布的候选，按原输入顺序。尚未切换时返回 None。
    pub fn composition(&self) -> Option<&[Candidate]> {
        self.selected.as_deref()
    }

    /// 取得完整目标组所有权，包括保留项及依赖。先用 [Registry::preview] 借用候选，
    /// 或保留输入下标映射，便于错误定位。由宿主限制并存计划总量与等待期限。
    pub fn prepare(&self, selected: Vec<Candidate>) -> Result<Plan, manifest::Error> {
        self.order(&selected)?;
        let replaced = self
            .installed
            .values()
            .map(|p| (p.rev.clone(), p.active.is_some()))
            .collect();
        Ok(Plan {
            epoch: self.epoch.clone(),
            attempt: Arc::new(()),
            selected,
            replaced,
        })
    }

    /// 消费计划和逐包许可，成功时原子替换全部注册，并永久封闭单项写入口。
    /// 空组表示全部卸载。任何拒绝都保留原注册及句柄，重试须重新准备并授权。
    ///
    /// 在整个调用期间（直至返回）将外部权限及策略变更与发布串行化。
    /// 通过基准和许可检查后，按依赖顺序向 check 提供整组候选，恰好调用一次。
    /// check 只核查当前写者、来源、权限、撤销与产品预算，不执行外部副作用。
    pub fn publish(
        &mut self,
        plan: Plan,
        grants: Vec<Grant>,
        check: impl FnOnce(&[&Candidate]) -> Result<(), Reject>,
    ) -> Result<(), Error> {
        let publication = self.stage(plan, grants)?;
        check(&publication.ordered()).map_err(Error::Rejected)?;
        publication.commit();
        Ok(())
    }

    pub(super) fn stage(
        &mut self,
        plan: Plan,
        grants: Vec<Grant>,
    ) -> Result<Publication<'_>, Error> {
        if plan.epoch != self.epoch {
            return Err(Error::Stale);
        }
        // 每个许可都持有尝试标记，直到它被消费前分配地址不能复用。
        let mut seen = BTreeSet::new();
        if grants.len() != plan.selected.len()
            || grants
                .iter()
                .any(|g| !Arc::ptr_eq(&g.attempt, &plan.attempt) || !seen.insert(g.index))
        {
            return Err(Error::Denied);
        }
        // 已验证的冻结输入与发布操作集合在计划有效期内均不可变。
        let order = self.order(&plan.selected).map_err(|_| Error::Stale)?;
        let installed = plan
            .selected
            .iter()
            .map(|p| {
                (
                    p.revision().id.clone(),
                    Installed {
                        rev: p.revision().clone(),
                        data: Arc::clone(&p.data),
                        active: Some(Uuid::new_v4()),
                    },
                )
            })
            .collect();
        Ok(Publication {
            registry: self,
            installed,
            selected: plan.selected,
            order,
            epoch: Uuid::new_v4().to_string(),
        })
    }

    // 只有实例宿主直接撤销整组，不再依赖新的计划许可。
    pub(super) fn revoke_all(&mut self) {
        self.invalidate_plans();
        self.installed.clear();
        self.selected = Some(Vec::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_and_parsed_snapshots_follow_their_owner_not_pending_grants_or_handles() {
        let mut registry = Registry::new(&["read"]).unwrap();
        let proposal = |r: &Registry| {
            let package=Candidate::builtin("stock",br#"{"version":1,"id":"book","capabilities":[{"name":"lookup","description":"list","operation":"read"}]}"#).unwrap();
            let weak = Arc::downgrade(&package.data);
            let plan = r.prepare(vec![package]).unwrap();
            let item = &plan.selected()[0];
            let grant = plan
                .grant(item.source(), item.revision(), &["read"])
                .unwrap();
            (plan, grant, weak)
        };
        let (abandoned, unused, discarded) = proposal(&registry);
        drop(abandoned);
        assert!(discarded.upgrade().is_none());
        drop(unused);

        let (initial, grant, live) = proposal(&registry);
        registry.publish(initial, vec![grant], |_| Ok(())).unwrap();
        let handle = registry.bind("lookup").unwrap();
        assert_eq!(live.strong_count(), 2); // 声明与当前路由
        let (attempt, grant, failed) = proposal(&registry);
        assert_eq!(
            registry.publish(attempt, vec![grant], |_| Err(Reject::Budget)),
            Err(Error::Rejected(Reject::Budget))
        );
        assert!(failed.upgrade().is_none());
        assert_eq!(registry.resolve(&handle), Ok("read"));

        let (replacement, grant, next) = proposal(&registry);
        registry
            .publish(replacement, vec![grant], |_| Ok(()))
            .unwrap();
        assert!(live.upgrade().is_none());
        assert!(registry.resolve(&handle).is_err());
        let unload = registry.prepare(vec![]).unwrap();
        registry.publish(unload, vec![], |_| Ok(())).unwrap();
        assert!(next.upgrade().is_none());

        let (final_plan, grant, last) = proposal(&registry);
        registry
            .publish(final_plan, vec![grant], |_| Ok(()))
            .unwrap();
        drop(registry);
        assert!(last.upgrade().is_none());
    }
}
