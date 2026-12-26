//! Linux 本机单工作保管。仅适用于受信宿主独占的原工作与两处专用私有目录。
//!
//! 先独立保留意图和 [Key]，再 [Journal::reserve]。每次原账本变更之后
//! 立即 [Journal::append]。仅原持有者停止后用 [load] 冷读，原证另行核实。
//! 产品必须核权、排除其他写入路径并保护根，保管锁不授权。两根及文件的
//! 设备号和 inode 在整个读取期内须稳定，不支持迁移、复制和跨挂载恢复。
//!
//! # 失败处置
//!
//! - 准备失败时不受理。未知时保留两个目录和原关联，严禁换址重建。
//! - 追加返回 [Error::Unconfirmed] 后读取 [Journal::status]，保留上次
//!   [Mark]、原证及效果键，停止新交接，原持有者完成隔离和必要的安全处置。
//! - 静止后按原关联和可信下界 [load]，再 [Readback::audit]。残缺、
//!   冲突、无证和核权失败均保留责任，不降级读取或重发。
//!
//! 参见仓库 docs/design/harnesswork/07-custody.md 的处置表及组合次序。
use super::{
    Entry, Event, Ledger, Receipt, WorkId, ledger,
    lifecycle::Action,
    rebuild::{self, Mark, Readback},
};
use sha2::{Digest, Sha256};
use std::{fs::File, sync::Arc};
mod files;
mod index;
pub mod resume;
use files::{Access, Pair, Roots};
type Hash = [u8; 32];

/// 原账本和完整工作身份。不能从待验文件反推。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub ledger: [u8; 16],
    pub work: WorkId,
}
impl Key {
    fn validate(&self) -> Result<(), Error> {
        if [
            &self.work.id,
            &self.work.scope.product,
            &self.work.scope.workspace,
        ]
        .iter()
        .all(|x| ledger::id(x))
        {
            Ok(())
        } else {
            Err(Error::Invalid)
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// 当前写者的确认位置。Uncertain 只能附最后一次成功位置，不能继续写。
pub enum Status {
    Ready,
    Confirmed(Mark),
    Uncertain(Option<Mark>),
}
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// 本次写入确认或同位重取。重取不能重复交接。
pub enum Ack {
    Stored(Mark),
    Known(Mark),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// 保管失败的脱敏分类。Unconfirmed 不能推断写入是否发生。
pub enum Error {
    Invalid,
    Foreign,
    Stale,
    Gap,
    Capacity,
    Busy,
    Occupied,
    Denied,
    Io,
    Unconfirmed,
    Fenced,
    Missing,
    Empty,
    Incomplete,
    Corrupt,
    Unsupported,
    Behind,
    Conflict,
    History(rebuild::Fault),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}

fn legal(start: usize, segment: &[Entry]) -> bool {
    if start == 0 {
        return match segment {
            [a] => matches!(a.event(), Event::Accepted(_)),
            [a, b] => {
                matches!(a.event(), Event::Accepted(_))
                    && matches!(b.event(),Event::Controlled(c) if c.command.action==Action::Start)
            }
            _ => false,
        };
    }
    match segment {
        [e] => {
            !matches!(e.event(), Event::StepClosed { .. } | Event::PlanClosed(_))
                && !matches!(e.event(),Event::Controlled(c) if c.command.action==Action::Close)
        }
        [a, b, c, d] => {
            matches!(a.event(), Event::StepClosed { .. })
                && matches!(b.event(), Event::StepClosed { .. })
                && matches!(c.event(), Event::PlanClosed(_))
                && matches!(d.event(),Event::Controlled(x) if x.command.action==Action::Close)
        }
        _ => false,
    }
}
/// 受理前准备的独占写者。释放不补写。静止后可用 [load] 只读重建。
/// 未确认时遵守[失败处置](index.html#失败处置)，原写者不能复用，独立接管限定 [resume] 的条件。
pub struct Journal {
    pair: Pair,
    key: Key,
    owner: Arc<()>,
    chain: Hash,
    stream: Sha256,
    len: usize,
    state: Status,
}
impl Journal {
    /// 先核实身份、唯一写者与保管位置，再为新工作准备双方文件。
    /// 专用目录须同用户且组和其他用户无权限，持有者全程独占。
    /// 新文件须保留属主读写位。任一缺失即返回 [Error::Unconfirmed]，
    /// 不修改权限、不清除已创建的文件。创建中断后
    /// 保留原意图和两处现场，不更换目录或绕过产品级核实。
    pub fn reserve(
        book: &mut Ledger,
        key: &Key,
        data: &File,
        control: &File,
    ) -> Result<Self, Error> {
        key.validate()?;
        if &key.work.scope != book.binding().0 || key.ledger != book.archive_id() {
            return Err(Error::Foreign);
        }
        let roots = Roots::acquire(data, control, Access::Reserve)?;
        book.reserve_work(&key.work.id)?;
        let mut pair = Pair::open(roots, Access::Reserve).map_err(|_| Error::Unconfirmed)?;
        let chain = index::init(key, &mut pair).map_err(|_| Error::Unconfirmed)?;
        Ok(Self {
            pair,
            key: key.clone(),
            owner: book.binding().1.clone(),
            chain,
            stream: Sha256::new(),
            len: 0,
            state: Status::Ready,
        })
    }
    /// 本实例最后确认情况，不从内存工作或文件长度推断成功。
    pub fn status(&self) -> Status {
        self.state.clone()
    }
    /// 在原账本本次登记后紧接着确认当前末尾。仅受理加启用和完整封账可合并。
    /// 同步 I/O 可能阻塞。首次 Stored 仍须另核交接条件，Known 不得重发。
    /// 失信后按[失败处置](index.html#失败处置)保留原证、效果键和已知位置。
    pub fn append(&mut self, book: &Ledger, head: &Receipt) -> Result<Ack, Error> {
        let previous = match &self.state {
            Status::Ready => None,
            Status::Confirmed(m) => Some(m),
            Status::Uncertain(_) => return Err(Error::Fenced),
        };
        if !Arc::ptr_eq(&self.owner, book.binding().1)
            || !Arc::ptr_eq(&self.owner, &head.owner)
            || head.work() != &self.key.work
        {
            return Err(Error::Foreign);
        }
        let entries = book.history(head.work()).map_err(|_| Error::Foreign)?;
        if entries.last().map(Entry::receipt) != Some(head) {
            return Err(Error::Stale);
        }
        if let Some(m) = previous
            && head.sequence() == m.sequence
        {
            if self.pair.stable().is_err() {
                self.state = Status::Uncertain(Some(m.clone()));
                return Err(Error::Unconfirmed);
            }
            return Ok(Ack::Known(m.clone()));
        }
        let start = previous.map_or(0, |m| m.sequence as usize + 1);
        let segment = entries.get(start..).ok_or(Error::Stale)?;
        if !legal(start, segment) {
            return Err(Error::Gap);
        }
        let bytes = if start == 0 {
            book.capture(head).map_err(Error::History)?.bytes
        } else {
            rebuild::suffix(segment).map_err(Error::History)?
        };
        let len = self.len + bytes.len();
        if len > rebuild::MAX_BYTES {
            return Err(Error::Capacity);
        }
        let stream = self.stream.clone().chain_update(&bytes);
        let digest = stream.clone().finalize().into();
        let mark = Mark {
            ledger: self.key.ledger,
            work: self.key.work.clone(),
            sequence: head.sequence(),
            digest,
        };
        let (ack, chain) = index::entry(self.chain, mark.sequence, len as u64, digest);
        // 直到两次同步和位置复核都成功，写者均不可再次确认。
        self.state = Status::Uncertain(previous.cloned());
        self.pair
            .append(&bytes, &ack)
            .map_err(|_| Error::Unconfirmed)?;
        self.chain = chain;
        self.stream = stream;
        self.len = len;
        self.state = Status::Confirmed(mark.clone());
        Ok(Ack::Stored(mark))
    }
}
/// 在所有相关写者停止后冷读。独立保留的下界必须是同一工作中的完整确认点。
/// 冲突时按[失败处置](index.html#失败处置)核实，禁止去掉下界再宣称成功。
/// 没有独立下界时无法识别整体回退。只读对象不授予写权或执行权。
/// 核对可见末尾及实际责任后，专用单工作可按 [resume] 将其 Mark 用作待选位置。
pub fn load(
    key: &Key,
    floor: Option<&Mark>,
    data: &File,
    control: &File,
) -> Result<Readback, Error> {
    key.validate()?;
    if let Some(m) = floor
        && (m.ledger != key.ledger || m.work != key.work)
    {
        return Err(Error::Foreign);
    }
    let pair = Pair::open(Roots::acquire(data, control, Access::Read)?, Access::Read)?;
    let checked = index::latest(&pair, key, floor)?;
    Readback::from_replay(&checked.mark, checked.book).map_err(Error::History)
}

#[cfg(test)]
thread_local! {static FAIL: std::cell::Cell<u8>=const{std::cell::Cell::new(0)};}
#[cfg(test)]
fn fault(stage: u8) -> Result<(), Error> {
    let mode = FAIL.get();
    if mode == stage || mode == stage + 10 {
        FAIL.set(0);
        if mode > 10 {
            panic!("simulated interruption before returning ACK")
        }
        return Err(Error::Io);
    }
    Ok(())
}
#[cfg(test)]
mod tests;
