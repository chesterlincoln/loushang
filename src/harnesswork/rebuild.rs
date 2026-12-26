//! 单工作历史只读重建。用原账本的 [`Ledger::capture`] 取得一帧。
//! 宿主按原授权独立保管 [`Mark`]。只将与此位置匹配的帧交给
//! [`Readback::open`]。读取历史与 [`Readback::audit`] 核对原证分开。
//! 不授予写入或执行权，不证明最新或目标交付。内部标识与 Debug 均须保密。
use super::{attempts::*, *};
use sha2::{Digest, Sha256};

mod check;
mod wire;
#[cfg(target_os = "linux")]
pub(super) use wire::{replay_book, suffix};

pub(super) const MAX_BYTES: usize = 32 * 1024 * 1024;
pub(super) const MAX_EVENTS: usize = 16_903;

/// 由独立受信位置提供的原账本、工作、末序号和整帧 SHA-256。禁止从待验帧推回。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub ledger: [u8; 16],
    pub work: WorkId,
    pub sequence: u64,
    pub digest: [u8; 32],
}
/// 完整有序工作帧与对应的内容标识。自身不表示已经持久确认。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub mark: Mark,
    pub bytes: Vec<u8>,
}

/// 捕获、重开或核实失败。错误不携带原内容，原库错误保留 Issue。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Fault {
    Foreign,
    Stale,
    Capacity,
    Corrupt,
    Unsupported,
    InvalidHistory,
    Mismatch,
    Outdated,
    Evidence(Issue),
}
impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Fault {}
impl Ledger {
    /// 只捕获本实例的工作末尾。先拒绝异实例，再拒绝过期位置。
    /// 完整编码成功仍须另行持久化与确认。首次调用也可能初始化
    /// [`Self::archive_id`]，应在可能产生副作用前先取得该标识。
    pub fn capture(&self, head: &Receipt) -> Result<Frame, Fault> {
        if !Arc::ptr_eq(&head.owner, self.binding().1) {
            return Err(Fault::Foreign);
        }
        let history = self
            .history(head.work())
            .map_err(|_| Fault::InvalidHistory)?;
        if history.last().map(Entry::receipt) != Some(head) {
            return Err(Fault::Stale);
        }
        let ledger = self.archive_id();
        let bytes = wire::encode(ledger, history)?;
        let mark = Mark {
            ledger,
            work: head.work().clone(),
            sequence: head.sequence(),
            digest: Sha256::digest(&bytes).into(),
        };
        Ok(Frame { mark, bytes })
    }
}

/// 固定截点的只读历史。每次打开拥有独立的回执身份。
pub struct Readback {
    mark: Mark,
    history: Vec<Entry>,
}
impl Readback {
    /// 宿主须在读取前限量并独立选定位置。仅接受同版历史，不查原库。
    ///
    /// 先查 32 MiB 与 16903 条的上限，再查摘要、帧格式及版本。
    /// 解码头后先核账本和工作，再查条数，最后依次解码事件和核实关系。
    /// 因此错账本且事件行损坏时，若摘要相符且头合法，优先返回 Foreign。
    pub fn open(mark: &Mark, bytes: &[u8]) -> Result<Self, Fault> {
        if bytes.len() > MAX_BYTES || mark.sequence >= MAX_EVENTS as u64 {
            return Err(Fault::Capacity);
        }
        if <[u8; 32]>::from(Sha256::digest(bytes)) != mark.digest {
            return Err(Fault::Corrupt);
        }
        Self::from_replay(mark, wire::replay_book(mark, bytes)?)
    }
    // 来源必须是已核实摘要的完整单工作重放。交出只读历史时销毁所有索引。
    pub(super) fn from_replay(mark: &Mark, book: Ledger) -> Result<Self, Fault> {
        let history = book.into_replayed().ok_or(Fault::InvalidHistory)?;
        Ok(Self {
            mark: mark.clone(),
            history,
        })
    }
    pub fn mark(&self) -> &Mark {
        &self.mark
    }
    /// 零号至指定截点的完整序列。旧截点用对应前缀和 View::replay。
    pub fn history(&self) -> &[Entry] {
        &self.history
    }
    /// 只重建历史阶段和进展。Unmanaged 不能用于解除目标启用隔离。
    pub fn view(&self) -> Result<View<'_>, Fault> {
        let head = self.history.last().ok_or(Fault::InvalidHistory)?.receipt();
        View::replay(head, &self.history).map_err(|_| Fault::InvalidHistory)
    }
    /// 按工作内操作号查历史位置。Close 返回最后一项。空查不证明从未执行。
    pub fn find(&self, operation: &str) -> Option<&Receipt> {
        self.history.iter().find_map(|e| {
            let id = match e.event() {
                Event::Accepted(a) => &a.operation,
                Event::Linked(l) => &l.operation,
                Event::Attempted(a) => &a.operation,
                Event::Reported(r, _) => &r.operation,
                Event::Controlled(c) => &c.command.operation,
                _ => return None,
            };
            (id == operation).then_some(e.receipt())
        })
    }
}

/// 来自原库的值，绑定其原始账本和工作，不得用待验历史冒充原证。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Original<T> {
    pub ledger: [u8; 16],
    pub work: WorkId,
    pub value: T,
}

/// 核实过的报告。attempt 和 subject 均为原工作内的序号。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    pub source: Source,
    pub attempt: u64,
    pub actor: String,
    pub effect: String,
    pub subject: Option<u64>,
    pub result: ObservationResult,
}
/// 原库确认的真实结果，停止时的 cancel 为原取消请求序号。
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ObservationResult {
    Failed(Failure),
    Produced(Artifact),
    Checked {
        artifact: Artifact,
        verdict: Verdict,
    },
    Stopped {
        cancel: u64,
        dispatched: bool,
    },
}
/// 由宿主按原绑定及现行权限准备的一次稳定取样。每次 audit 前重新取样。
/// 验证真实来源、分支祖先、方法、身份和处置。读取中变化须返回 Issue。
/// 只读同步访问，适配器负责限时及中止。不得持锁等待、重入或执行动作。
pub trait ArchiveReader {
    fn admission(&self, work: &WorkId) -> Result<Original<Admission>, Issue>;
    fn read(&self, source: &Source) -> Result<Original<Observation>, Issue>;
    fn current(&self, work: &WorkId) -> Result<Original<Artifact>, Issue>;
}
/// 仅表示原报告核实份数与匹配的产物。零份、失败或未决也可能有相符依据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Support {
    pub reports: usize,
    pub material: Option<Artifact>,
}

#[cfg(test)]
mod tests;
