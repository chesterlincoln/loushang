//! 在受信宿主内核对单项工作及其交付依据。会话活动单独读取。
//!
//! 调用前核权并固定原库与产品的共同截点。返回值只供有权查看全部来源的本地调用者
//! 使用。回执和 Debug 可能包含内部标识，不可直接外发、写日志或用作授权。
use crate::apphost;
use crate::harnesswork::{
    Error, Ledger, Receipt, View, WorkId,
    attempts::{Artifact, Evidence, Finding, Issue, Progress, Reader, Verdict},
    lifecycle::{Outcome, Phase, State},
};

/// 原产品独立保管的交付确认，精确绑定封账回执、检查报告回执和受检版本。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Confirmation {
    pub close: Receipt,
    pub check: Receipt,
    pub artifact: Artifact,
}

/// 由绑定工作时的受信读取器提供。全部读取须在同一不可变截点完成，
/// 不得重入写者、持锁等待外部 I/O 或在读取中切换来源。
pub trait Product: Reader {
    /// 核实原交付记录、受理绑定、目标与方法版本、全部门槛、授权和当前适用性。
    /// 无有效确认返回 None，查不清返回 Err，不能从查询参数现造确认。
    fn confirmation(&self, work: &WorkId) -> Result<Option<Confirmation>, Issue>;
}

/// 本次读取能否采用产品确认。不能据此启动、恢复或撤销任何工作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Delivery {
    /// 缺少查询前提，未询问产品。既往的交付事实仍保留。
    Withheld,
    /// 产品明确没有当前有效的确认。
    Absent,
    /// 产品暂时或永久无法查清。
    Unclear(Issue),
    /// 产品返回的回执或版本与本工作不符。
    Mismatch,
    /// 产品在本次读取时明确确认同一版交付。
    Confirmed,
}

/// 原库重查结果。即使产物仍是当前版本，检查结论也可能为拒绝。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inspection {
    /// 无尝试或末次尝试尚无报告，未核对当前产物。
    NoLatestReport,
    /// 已核对报告，末次失败或停止，未核对当前产物。
    ReportsOnly,
    /// 全部报告相符，末次产出或检查所指产物仍是当前版本。
    Current,
    /// 产物或环境已换代。
    Outdated,
    /// 原材料不可查或报告关联不符，保留原始错误。
    Unknown(Error),
}

/// 本次读取的自有样本。即使工作未推进，产品确认和原材料也可能在读取后变化。
#[derive(Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub head: Receipt,
    pub state: State,
    pub execution: Progress,
    pub inspection: Inspection,
    pub delivery: Delivery,
}

/// 从同一账本的当前末尾及原绑定读取器核对双步骤、单产物工作。
/// 无控制的工作只能查看进展，首次尝试前尚无绑定可核对。
///
/// # Errors
///
/// 未知工作、历史或绑定不符时整次失败。材料和产品取证失败保留在样本中。
/// 宿主交付前须再次核实访问权、当前选择与时效，丢弃迟到结果。
pub fn read(
    ledger: &Ledger,
    head: &Receipt,
    src: &Evidence<impl Product>,
) -> Result<Snapshot, Error> {
    let history = View::replay(head, ledger.history(head.work())?)?;
    let inspection = classify(ledger.inspect(head, src))?;
    let delivery = match (&history.lifecycle().phase, history.progress(), &inspection) {
        (
            Phase::Terminal(Outcome::Completed),
            Progress::Observed(
                check,
                Finding::Checked {
                    artifact,
                    verdict: Verdict::Passed,
                },
            ),
            Inspection::Current,
        ) => lookup(src.reader(), head, check, artifact),
        _ => Delivery::Withheld,
    };
    Ok(Snapshot {
        head: head.clone(),
        state: history.lifecycle().clone(),
        execution: history.progress().clone(),
        inspection,
        delivery,
    })
}

fn lookup(
    product: &impl Product,
    head: &Receipt,
    check: &Receipt,
    artifact: &Artifact,
) -> Delivery {
    match product.confirmation(head.work()) {
        Ok(Some(proof))
            if proof.close == *head && proof.check == *check && proof.artifact == *artifact =>
        {
            Delivery::Confirmed
        }
        Ok(Some(_)) => Delivery::Mismatch,
        Ok(None) => Delivery::Absent,
        Err(issue) => Delivery::Unclear(issue),
    }
}

fn classify(result: Result<Progress, Error>) -> Result<Inspection, Error> {
    Ok(match result {
        Ok(Progress::Observed(_, Finding::Checked { .. } | Finding::Produced(_))) => {
            Inspection::Current
        }
        Ok(Progress::Observed(_, Finding::Failed(_) | Finding::Stopped { .. })) => {
            Inspection::ReportsOnly
        }
        Ok(Progress::Idle | Progress::Pending(_)) => Inspection::NoLatestReport,
        Err(Error::Outdated) => Inspection::Outdated,
        Err(e @ (Error::Evidence(_) | Error::Mismatch)) => Inspection::Unknown(e),
        Err(e) => return Err(e),
    })
}

/// 指定会话视图中的活动样本，身份由调用方维护。游标仅指会话记录位置。
#[derive(Debug, PartialEq, Eq)]
pub struct SessionActivity {
    pub phase: apphost::Phase,
    pub cursor: u64,
}

/// 单独读取当前会话。阶段变化不要求游标推进，也不说明任何指定工作的结果。
pub fn activity(view: &apphost::View) -> SessionActivity {
    SessionActivity {
        phase: view.phase.clone(),
        cursor: view.cursor,
    }
}
