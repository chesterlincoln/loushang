//! 受信产品在单一写者下登记工作与模型准备之间的关系。
//!
//! 由宿主在原始受理时创建唯一的 [Book]。先持久保存意图，追加准备后
//! 再独立保存确认。保存失败或交接不明时隔离原件，停写并复核原事务。
//! 重新打开只恢复查证依据。读写权限、装配、代次、互斥及原件新鲜度均由
//! 宿主独立保证。不得向插件或客户端转交原件，不能据此重发或结案。
mod audit;
mod index;
mod wire;
pub use audit::Status;
pub use wire::Frame;

use crate::{
    harness::{
        Binding, ReplyAnchor,
        governance::Sampling,
        model_input::{Projection, archive::Checkpoint, gate::Site},
    },
    harnesswork::{
        Event, Origin,
        rebuild::{self, Mark},
    },
};
use index::Index;
use serde::{Deserialize, Serialize};

type Id = [u8; 32];
type R<T> = Result<T, Error>;
const MAX_ATTEMPTS: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// 输入或编码不合约定。
    Invalid,
    /// 与已登记的身份、顺序或前驱不符。
    Conflict,
    /// 缺少原件、位置或匹配的独立依据。
    Evidence,
    /// 超过单册或查询上限。
    Capacity,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}

/// 同一逻辑采样由全部重试共用。自行提供时须证明所有字段来自同一原始现场。
#[derive(Clone, PartialEq, Eq)]
pub struct Sample {
    pub origin: Origin,
    /// 由原宿主独立分配的准备日志标识，每个来源独占一条新链。
    pub source: Id,
    pub site: Site,
    pub binding: Binding,
    pub begin: u64,
    pub round: u16,
    pub product_revision: String,
    pub reply: ReplyAnchor,
}

impl Sample {
    /// 在 Authority::bind 持有原采样时调用。调用方另核账号、路由和原装配。
    pub fn capture(origin: Origin, source: Id, site: Site, s: &Sampling<'_>) -> R<Self> {
        if s.head != s.reply_anchor.head() || s.binding.model != s.model.id().to_string() {
            return Err(Error::Invalid);
        }
        let sample = Self {
            origin,
            source,
            site,
            binding: s.binding.clone(),
            begin: s.begin,
            round: s.round,
            product_revision: s.product_revision.into(),
            reply: s.reply_anchor.clone(),
        };
        sample.validate()?;
        Ok(sample)
    }

    fn validate(&self) -> R<()> {
        if self.source == [0; 32]
            || self.origin.session != self.binding.session
            || !(1..=self.reply.head()).contains(&self.begin)
            || self.round == 0
        {
            return Err(Error::Invalid);
        }
        for name in [&self.product_revision, &self.binding.model] {
            if !valid_label(name) {
                return Err(Error::Invalid);
            }
        }
        Ok(())
    }
}

fn valid_label(s: &str) -> bool {
    s.len() <= 256 && !s.trim().is_empty() && !s.chars().any(char::is_control)
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone)]
struct Input {
    call: String,
    number: u16,
    logical: Id,
    prepared: Id,
}

impl From<&Projection> for Input {
    fn from(p: &Projection) -> Self {
        Self {
            call: p.call_id().into(),
            number: p.attempt(),
            logical: p.logical_digest(),
            prepared: p.prepared_digest(),
        }
    }
}

/// 登记保留身份和内容摘要，不复制请求正文。
pub struct Attempt {
    sample: Sample,
    input: Input,
    before: Checkpoint,
    at: Option<Checkpoint>,
}
impl Attempt {
    pub fn sample(&self) -> &Sample {
        &self.sample
    }
    pub fn call_id(&self) -> &str {
        &self.input.call
    }
    pub fn number(&self) -> u16 {
        self.input.number
    }
    pub fn before(&self) -> Checkpoint {
        self.before
    }
    /// 宿主记录的追加回执。用 [Book::audit] 另行核实原链与内容。
    pub fn confirmed(&self) -> Option<Checkpoint> {
        self.at
    }
}

/// 一份原工作，最多 4096 笔。宿主须保留第零帧，不能凭新帧补建旧工作。
pub struct Book {
    accepted: Mark,
    index: Index,
    rows: Vec<Attempt>,
}

impl Book {
    /// 仅用于首次受理。后续查询用 [Self::restore] 复原独立保管的最新帧。
    pub fn new(work: &rebuild::Readback) -> R<Self> {
        let [entry] = work.history() else {
            return Err(Error::Invalid);
        };
        let Event::Accepted(a) = entry.event() else {
            return Err(Error::Invalid);
        };
        Ok(Self {
            accepted: work.mark().clone(),
            index: Index::new(&a.origins),
            rows: Vec::new(),
        })
    }
    pub fn accepted(&self) -> &Mark {
        &self.accepted
    }
    /// 全册登记顺序。只有最后一笔允许缺确认。
    pub fn attempts(&self) -> &[Attempt] {
        &self.rows
    }
    /// 查找原始采样的全部尝试。未命中不证明没有投递。
    pub fn by_site(&self, source: Id, site: Site) -> impl Iterator<Item = &Attempt> {
        self.rows
            .iter()
            .filter(move |r| r.sample.source == source && r.sample.site == site)
    }
    /// 在准备追加前登记。调用方须在返回准许之前独立保存 [Self::freeze] 的结果。
    pub fn intent(&mut self, s: &Sample, before: Checkpoint, p: &Projection) -> R<()> {
        self.register(Attempt {
            sample: s.clone(),
            input: p.into(),
            before,
            at: None,
        })
    }

    fn register(&mut self, row: Attempt) -> R<()> {
        if self.rows.len() >= MAX_ATTEMPTS {
            return Err(Error::Capacity);
        }
        row.sample.validate()?;
        self.index
            .insert(&self.accepted.work.scope, &self.rows, &row)?;
        self.rows.push(row);
        Ok(())
    }

    /// 只接受原追加实际返回的回执，禁止从读回位置补造。保存新帧后再交还控制。
    pub fn confirm(&mut self, site: Site, at: Checkpoint, p: &Projection) -> R<()> {
        let last = self.rows.last_mut().ok_or(Error::Conflict)?;
        if last.at.is_some()
            || last.sample.site != site
            || last.input != p.into()
            || at.count != last.before.count + 1
        {
            return Err(Error::Conflict);
        }
        last.at = Some(at);
        Ok(())
    }
}

/// 在已获读权、完整且现行的最多 256 册中反查。只检查目标链的归属冲突。
pub fn owner<'a>(books: &[&'a Book], source: Id, site: Site) -> R<&'a Book> {
    if books.len() > 256 {
        return Err(Error::Capacity);
    }
    let mut found = None;
    let mut seen = std::collections::BTreeSet::new();
    for &book in books {
        let mark = book.accepted();
        let work = &mark.work;
        if !seen.insert((
            mark.ledger,
            &work.scope.product,
            &work.scope.workspace,
            &work.id,
        )) {
            return Err(Error::Conflict);
        }
        if book.index.owns(source) && found.replace(book).is_some() {
            return Err(Error::Conflict);
        }
    }
    found
        .filter(|book| book.by_site(source, site).next().is_some())
        .ok_or(Error::Evidence)
}
