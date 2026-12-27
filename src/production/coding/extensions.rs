//! 嵌入式 Coding 会话的只读扩展。
//!
//! 受信外层持有真实会话写权。回答关联原 [Ticket]，模型结果关联原 [Offer]。
//! 每次操作均需与撤权、控制权变化串行至返回。不要将宿主对象交给扩展或模型。
use super::{BUILTINS, Coding, signatures};
use crate::{
    ai::{Tool, ToolCall},
    harness::{
        Binding,
        governance::{Product, Request, call_key},
        plugins::{
            Handle, Registry,
            assembly::{self, Grant, Plan, Reject},
            manifest::{self, Candidate},
        },
    },
    hosting::Workspace,
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use uuid::Uuid;

const TOOL_LIMIT: usize = 128;
const MAX_WAIT: Duration = Duration::from_secs(3600);

/// 仅含分类与安全下标，避免打印权限、路径或原始声明。
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    Invalid,
    Denied,
    Busy,
    Stale,
    Expired,
    Manifest(manifest::Error),
    Assembly(assembly::Error),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "extension {self:?}")
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Manifest(err) => Some(err),
            Self::Assembly(err) => Some(err),
            _ => None,
        }
    }
}

struct Scope {
    binding: Binding,
    writer: String,
}
/// 同一宿主和写者的一代权限。外层负责认证，不能凭可见字段恢复权限。
pub struct Authority(Arc<Scope>);
impl Authority {
    pub fn binding(&self) -> &Binding {
        &self.0.binding
    }
    pub fn writer(&self) -> &str {
        &self.0.writer
    }
}

/// 一次提案的身份。丢弃不会撤销待审项，主动拒绝请用 [Host::decline]。
pub struct Ticket(Arc<()>);
struct Pending {
    key: Arc<()>,
    deadline: Instant,
    plan: Plan,
}

/// 当前版本的完整工具快照。保存至原模型请求结束，避免按名重绑迟到的调用。
pub struct Offer {
    scope: Arc<Scope>,
    generation: Uuid,
    tools: Vec<Tool>,
}
impl Offer {
    /// 供核对完整 Coding 预算，三个内置操作不能通过只读别名入口调用。
    pub fn tools(&self) -> &[Tool] {
        &self.tools
    }
}

/// 一次读取准备。只固定调用和工具版本，文件内容在实际读取时取得。
pub struct Read {
    handle: Handle,
    key: String,
    call: ToolCall,
}

/// 一份已绑定 Coding、一个写者代次和至多一份待审计划。释放即终止。
pub struct Host {
    product: Coding,
    scope: Arc<Scope>,
    pending: Option<Pending>,
}

fn valid_label(s: &str) -> bool {
    (1..=512).contains(&s.len()) && !s.trim().is_empty() && !s.chars().any(char::is_control)
}

fn clear_routes(registry: &mut Registry) -> Result<(), Error> {
    let empty = registry.prepare(vec![]).map_err(Error::Manifest)?;
    registry
        .publish(empty, vec![], |_| Ok(()))
        .map_err(Error::Assembly)
}

impl Pending {
    // 在 PL02 的独占提交点前核对完整产品，成功后检查单调时限。
    fn publish(
        self,
        registry: &mut Registry,
        binding: &Binding,
        grants: Vec<Grant>,
        check: impl FnOnce(&Binding, &[&Candidate], &[Tool]) -> Result<(), Reject>,
        now: impl FnOnce() -> Instant,
    ) -> Result<(), Error> {
        let mut expired = false;
        let result = registry.publish(self.plan, grants, |ordered| {
            let aliases = ordered.iter().flat_map(|package| {
                package
                    .contributions()
                    .iter()
                    .map(|c| (package.revision(), c))
            });
            let tools: Vec<_> = signatures(&BUILTINS, aliases)
                .take(TOOL_LIMIT + 1)
                .collect();
            if tools.len() > TOOL_LIMIT {
                return Err(Reject::Budget);
            }
            check(binding, ordered, &tools)?;
            if now() >= self.deadline {
                expired = true;
                return Err(Reject::Cancelled);
            }
            Ok(())
        });
        if expired {
            Err(Error::Expired)
        } else {
            result.map_err(Error::Assembly)
        }
    }
}

impl Host {
    /// 使用已打开会话的原绑定。工作区须匹配，仅接受 coding.repair.v1。
    /// 由调用者持有真实写锁，并在进入前核对当前模型和写者。
    pub fn open(
        workspace: Workspace,
        binding: Binding,
        writer: &str,
    ) -> Result<(Self, Authority), Error> {
        // 会话层校验目前不对产品公开，与真实 Session::open 对照测试。
        if !valid_label(writer)
            || !(1..=96).contains(&binding.session.len())
            || !binding
                .session
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
            || binding.model.len() > 4096
            || binding.model.trim().is_empty()
            || binding.model.chars().any(char::is_control)
            || binding.product != "coding.repair.v1"
            || binding.workspace != workspace.identity()
        {
            return Err(Error::Invalid);
        }
        let scope = Arc::new(Scope {
            binding,
            writer: writer.into(),
        });
        let mut registry = Registry::new(&BUILTINS).map_err(|_| Error::Invalid)?;
        clear_routes(&mut registry)?;
        let product = Coding::new(workspace, registry);
        let access = Authority(Arc::clone(&scope));
        Ok((
            Self {
                product,
                scope,
                pending: None,
            },
            access,
        ))
    }

    fn allowed(&self, access: &Authority) -> Result<(), Error> {
        if Arc::ptr_eq(&self.scope, &access.0) {
            Ok(())
        } else {
            Err(Error::Denied)
        }
    }

    /// 为本次操作固定原完整工具版本。
    pub fn offer(&self, access: &Authority) -> Result<Offer, Error> {
        self.allowed(access)?;
        Ok(Offer {
            scope: Arc::clone(&self.scope),
            generation: self.product.generation,
            tools: self.product.tools(),
        })
    }

    /// 只有发布成功或写权交接才更换版本。
    pub fn revision(&self, access: &Authority) -> Result<String, Error> {
        self.allowed(access)?;
        Ok(self.product.revision())
    }

    /// 按原选取顺序查询当前组，供批准人核对影响。
    pub fn composition(&self, access: &Authority) -> Result<&[Candidate], Error> {
        self.allowed(access)?;
        self.product.plugins.composition().ok_or(Error::Stale)
    }

    /// 提议完整替换。显式包含所有依赖与保留项，空组用于全部卸载。
    /// 最长等待一小时。仅允许一个待审项，过期后可由下次请求回收。
    pub fn propose(
        &mut self,
        access: &Authority,
        selected: Vec<Candidate>,
        timeout: Duration,
    ) -> Result<Ticket, Error> {
        self.allowed(access)?;
        if timeout.is_zero() || timeout > MAX_WAIT {
            return Err(Error::Invalid);
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|p| Instant::now() < p.deadline)
        {
            return Err(Error::Busy);
        }
        self.pending = None;
        let plan = self
            .product
            .plugins
            .prepare(selected)
            .map_err(Error::Manifest)?;
        if plan
            .selected()
            .iter()
            .flat_map(|p| p.contributions())
            .any(|c| c.operation != "read")
        {
            return Err(Error::Denied);
        }
        let key = Arc::new(());
        let deadline = Instant::now().checked_add(timeout).ok_or(Error::Invalid)?;
        self.pending = Some(Pending {
            key: Arc::clone(&key),
            deadline,
            plan,
        });
        Ok(Ticket(key))
    }

    /// 查看原计划。只按本次已核准的来源、修订和操作签发逐包许可。
    pub fn review(&mut self, access: &Authority, ticket: &Ticket) -> Result<&Plan, Error> {
        self.allowed(access)?;
        let p = self
            .pending
            .as_ref()
            .filter(|p| Arc::ptr_eq(&p.key, &ticket.0))
            .ok_or(Error::Stale)?;
        if Instant::now() >= p.deadline {
            self.pending = None;
            return Err(Error::Expired);
        }
        self.pending.as_ref().map(|p| &p.plan).ok_or(Error::Stale)
    }

    /// 拒绝或断连时结束原提案，保留已发布工具。
    pub fn decline(&mut self, access: &Authority, ticket: &Ticket) -> Result<(), Error> {
        self.review(access, ticket)?;
        self.pending = None;
        Ok(())
    }

    /// 命中票据后只尝试一次。受信 check 在完整许可和预算检查后核实外部
    /// 权限、来源及模型可用性。不要产生外部副作用，截止时间不会抢占回调。
    /// 空组也须由外层取得批准。任何失败均保留原版本和路由。
    pub fn accept(
        &mut self,
        access: &Authority,
        ticket: &Ticket,
        grants: Vec<Grant>,
        check: impl FnOnce(&Binding, &[&Candidate], &[Tool]) -> Result<(), Reject>,
    ) -> Result<(), Error> {
        self.review(access, ticket)?;
        let pending = self.pending.take().ok_or(Error::Stale)?;
        let next = Uuid::new_v4();
        pending.publish(
            &mut self.product.plugins,
            &self.scope.binding,
            grants,
            check,
            Instant::now,
        )?;
        self.product.generation = next;
        Ok(())
    }

    /// 写者变更或撤权时清空全部别名和待审项。同名交接也换代。
    pub fn transfer(&mut self, access: &Authority, writer: &str) -> Result<Authority, Error> {
        self.allowed(access)?;
        if !valid_label(writer) {
            return Err(Error::Invalid);
        }
        let next = Arc::new(Scope {
            binding: self.scope.binding.clone(),
            writer: writer.into(),
        });
        let generation = Uuid::new_v4();
        clear_routes(&mut self.product.plugins)?;
        self.pending = None;
        self.product.generation = generation;
        self.scope = Arc::clone(&next);
        Ok(Authority(next))
    }

    /// 仅允许原快照对应的只读别名和已明确授权的文件，不接受额外参数。
    pub fn prepare_read(
        &self,
        access: &Authority,
        offer: &Offer,
        call: ToolCall,
    ) -> Result<Read, Error> {
        self.allowed(access)?;
        if !Arc::ptr_eq(&self.scope, &offer.scope) || self.product.generation != offer.generation {
            return Err(Error::Stale);
        }
        if !valid_label(&call.id) {
            return Err(Error::Invalid);
        }
        let handle = self
            .product
            .plugins
            .bind(&call.name)
            .map_err(|_| Error::Denied)?;
        let args = call
            .arguments
            .as_object()
            .filter(|m| m.len() == 1)
            .ok_or(Error::Invalid)?;
        let path = args
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or(Error::Invalid)?;
        if !self.product.workspace.files().any(|p| p == path) {
            return Err(Error::Denied);
        }
        let key = call_key(&self.product, &call).ok_or(Error::Denied)?;
        Ok(Read { handle, key, call })
    }

    /// 消费一次准备。重核实际路由、产品签名和工作区读取许可。
    pub fn read(&self, access: &Authority, prepared: Read) -> Result<String, Error> {
        self.allowed(access)?;
        if self.product.plugins.resolve(&prepared.handle) != Ok("read")
            || call_key(&self.product, &prepared.call).as_ref() != Some(&prepared.key)
        {
            return Err(Error::Stale);
        }
        match self.product.inspect(&prepared.call) {
            Request::Observed(out) if !out.failed => Ok(out.content),
            _ => Err(Error::Denied),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_check_must_finish_strictly_before_deadline() {
        let binding = Binding {
            session: "s".into(),
            product: "coding.repair.v1".into(),
            model: "offline".into(),
            workspace: "local".into(),
        };
        let mut registry = Registry::new(&BUILTINS).unwrap();
        let deadline = Instant::now() + Duration::from_secs(1);
        for now in [
            deadline,
            deadline + Duration::from_nanos(1),
            deadline - Duration::from_nanos(1),
        ] {
            let before = registry.generation().to_owned();
            let pending = Pending {
                key: Arc::new(()),
                deadline,
                plan: registry.prepare(vec![]).unwrap(),
            };
            let result = pending.publish(&mut registry, &binding, vec![], |_, _, _| Ok(()), || now);
            if now < deadline {
                result.unwrap();
                assert_ne!(registry.generation(), before);
            } else {
                assert_eq!(result, Err(Error::Expired));
                assert_eq!(registry.generation(), before);
            }
        }
    }
}
