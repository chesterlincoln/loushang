//! 已选方法的同步静态检查。无资源装载、授权或执行。
//!
//! 用 [`Method::compile`] 获取候选，按 [`Plan::stages`] 查看步骤。
//! 模板调整请克隆 [`Plan::definition`] 后用 [`Plan::revise`] 重新检查。
//! 计划和定义可能含用户输入，不能直接写入日志。

mod graph;
mod validation;

use std::fmt;

// 每阶段的严格祖先集合占一个 u128，所有列表共用同一上限。
const MAX_ITEMS: usize = u128::BITS as usize;

/// 一份可编辑的方法定义。id 在产品来源内标识方法，revision 从正整数起。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Method {
    pub id: String,
    pub revision: u64,
    pub purpose: String,
    pub roles: Vec<Role>,
    pub stages: Vec<Stage>,
}

/// 职责说明供人审阅，分工决定阶段可声明的内容。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Role {
    pub id: String,
    pub responsibility: String,
    pub duty: Duty,
}

/// 生产者提供预期产物，检查者针对严格上游产物提出验收要求。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Duty {
    Produce,
    Review,
}

/// after 列出直接前置阶段 id。产物和门槛只能填写其中一组且不能为空。
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Stage {
    pub id: String,
    pub role: String,
    pub after: Vec<String>,
    pub capabilities: Vec<String>,
    pub constraints: Vec<String>,
    pub outputs: Vec<String>,
    pub gates: Vec<Gate>,
}

/// 检查阶段对一项预期产物提出的必要条件，所有门槛均须满足。
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Gate {
    pub artifact: String,
    pub check: Check,
}

/// 产品词汇中的条件与证据类型，匹配时必须成对。
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Check {
    pub criterion: String,
    pub evidence: String,
}

/// 受信产品为某个角色提供的支持项，只用于匹配。产品另行确认组合、主体隔离和授权。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Support {
    pub role: String,
    pub duty: Duty,
    pub capabilities: Vec<String>,
    pub constraints: Vec<String>,
    pub checks: Vec<Check>,
}

/// 不可变的候选快照。是否受理、实际进度与结果由工作层记录。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Plan {
    source: Method,
    order: Vec<usize>,
}

impl Plan {
    /// 原始声明顺序的完整独立快照。
    pub fn definition(&self) -> &Method {
        &self.source
    }
    /// 按所有前置排定候选顺序，就绪时优先采用原声明位置靠前的阶段。
    pub fn stages(&self) -> impl Iterator<Item = &Stage> {
        self.order.iter().map(|&i| &self.source.stages[i])
    }
    /// 对同名、更高修订的定义重新编译。切换方法应直接调用 [`Method::compile`]。
    pub fn revise(&self, candidate: &Method, support: &[Support]) -> Result<Plan, Error> {
        if candidate.id != self.source.id || candidate.revision <= self.source.revision {
            return Err(error(Problem::Revision, Field::Revision, 0));
        }
        candidate.compile(support)
    }
}

/// 拒绝原因。Revision 要核对方法名相同且修订严格递增，初次编译也要求修订为正。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Problem {
    Invalid,
    Limit,
    Duplicate,
    Unknown,
    Cycle,
    WrongDuty,
    Unordered,
    Unchecked,
    Unsupported,
    Revision,
}

/// 出错的数据类别。RoleRef 属于阶段，Supported 开头的字段属于产品支持项。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Field {
    Method,
    Revision,
    Purpose,
    Role,
    Responsibility,
    Stage,
    RoleRef,
    After,
    Capability,
    Constraint,
    Output,
    Gate,
    Support,
    SupportedCapability,
    SupportedConstraint,
    SupportedCheck,
}

/// 原始声明的零基位置。index 是角色、阶段或支持项下标，整体错误为 0；item 定位内层元素。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Error {
    pub problem: Problem,
    pub field: Field,
    pub index: usize,
    pub item: Option<usize>,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} {:?}[{}]", self.problem, self.field, self.index)?;
        if let Some(i) = self.item {
            write!(f, "[{i}]")?;
        }
        Ok(())
    }
}
impl std::error::Error for Error {}

fn error(problem: Problem, field: Field, index: usize) -> Error {
    Error {
        problem,
        field,
        index,
        item: None,
    }
}
fn at(problem: Problem, field: Field, index: usize, item: usize) -> Error {
    Error {
        item: Some(item),
        ..error(problem, field, index)
    }
}

impl Method {
    /// 检查声明、角色支持、依赖与门槛，成功后复制定义。失败仅返回一处错误。
    ///
    /// 每组列表最多 128 项。标识为 1 至 64 字节 ASCII，以字母或数字开头，
    /// 后续可含点、短横线、下划线。说明须为非空白单行文本，最多 2048 字节。
    /// 合法的额外支持项和未被阶段使用的角色不参与匹配。
    pub fn compile(&self, support: &[Support]) -> Result<Plan, Error> {
        validation::check_method(self, support)?;
        let order = graph::order(&self.stages)?;
        Ok(Plan {
            source: self.clone(),
            order,
        })
    }
}
