//! 重启后续写专用单项工作。只供已独立核权的产品宿主使用。
//!
//! 原账本必须从受理前就专用于此工作。宿主先确认全部旧写者停止、旧控制失效，
//! 持有工作区唯一控制并独立核对 [super::load] 得到的完整历史，再显式调用
//! [Writer::open]。不能接管共享账本、未启用工作、终局或 Series。
//! 目录和记录均不能产生执行权。不要将内部标识、证据或 Debug 输出外发。
//!
//! 详见 docs/design/harnesswork/08-resume.md 与 work_resume、work_resume_close 示例。
use super::{Error as Store, *};
use crate::harnesswork::{
    Error as Work, Link, Source, View, attempts::*, lifecycle::*, rebuild::*,
};

#[derive(Clone, Debug, PartialEq, Eq)]
/// 一次全新登记。必须使用本写者的回执，所有旧操作均从 [Writer::find] 核对。
pub enum Update {
    Link(Link),
    Attempt(Attempt),
    Report(Report),
    Control(Command),
}
#[derive(Clone, Debug, PartialEq, Eq)]
/// 来自原执行者的处置，位置均为原工作内序号。dispatch 是派发事件而非意图位置。
/// 外部未结清或不能排除迟到启动时应返回 Issue，禁止编造此值。
pub struct Settlement {
    pub attempt: u64,
    pub step: String,
    pub actor: String,
    pub effect: String,
    pub subject: Option<u64>,
    pub dispatch: Option<u64>,
    pub cancel: Option<u64>,
    pub result: Disposition,
}
#[derive(Clone, Debug, PartialEq, Eq)]
/// 实际执行处置，不替代独立的来源交接和报告。
pub enum Disposition {
    /// 有肯定证据表明未启动。已登记派发仍不得重发。
    NeverStarted,
    /// 已结清。包含的结果须在取得写者前就与历史相容。
    Finished(Box<Observation>),
}

/// 产品绑定的原始证据及当前控制。所有方法只读、同步、可重复。
/// 在操作间刷新稳定快照，禁止根据待验历史制造原证、重入或持锁等待。
/// 快照在同一操作期间变化、无法核权或无法确认时须返回 Issue。
pub trait Authority: ArchiveReader {
    /// 从产品独立保管的实际确认查下界。缺首确认、介质未核清或原写者未静止必须拒绝。
    fn anchor(&self, key: &Key) -> Result<Mark, Issue>;
    /// None 表示接管，在双根重新同步前后各查一次。Some 表示每笔具体操作。
    /// 核实独占、控制代次、单工作前提、原处置、关联与防回退，检查原始证书和来源。
    /// 为在途责任保留来源及其顺序、额度和操作号。记录权不替代实际执行授权。
    fn authorize(
        &self,
        mark: &Mark,
        history: &[Entry],
        update: Option<&Update>,
    ) -> Result<(), Issue>;
    /// 从原执行者取得未报告意图的真实处置。未知时拒绝接管，禁止猜测失败。
    fn settled(&self, key: &Key, attempt: u64) -> Result<Original<Settlement>, Issue>;
    /// Resume、Dispatch 和 Close 使用新的控制依据。历史证书不可代替。
    fn certify(&self, head: &Receipt, command: &Command) -> Result<Certificate, Issue>;
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// 保留原保管和业务错误。追加失信后保留现场及原执行责任，禁止自动重试。
pub enum Error {
    Store(Store),
    Work(Work),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Work(e) => Some(e),
            Self::Store(e) => Some(e),
        }
    }
}
impl From<Store> for Error {
    fn from(x: Store) -> Self {
        Self::Store(x)
    }
}
impl From<Work> for Error {
    fn from(x: Work) -> Self {
        Self::Work(x)
    }
}
impl From<Issue> for Error {
    fn from(x: Issue) -> Self {
        Self::Work(Work::Evidence(x))
    }
}

struct Bound<R> {
    service: R,
    key: Key,
    owner: Arc<()>,
    settled: std::cell::OnceCell<(u64, Disposition)>,
}
impl<R> Bound<R> {
    fn original<T>(&self, x: Original<T>) -> Result<T, Issue> {
        if self.key.ledger != x.ledger || self.key.work != x.work {
            return Err(Issue::Corrupt);
        }
        Ok(x.value)
    }
    fn at(&self, sequence: u64) -> Receipt {
        Receipt {
            owner: self.owner.clone(),
            work: self.key.work.clone(),
            sequence,
        }
    }
}
impl<R: Authority> Reader for Bound<R> {
    fn read(&self, s: &Source) -> Result<Proof, Issue> {
        let v = self.original(self.service.read(s)?)?;
        if let Some((attempt, result)) = self.settled.get()
            && v.attempt == *attempt
        {
            let matches = match result {
                Disposition::NeverStarted => matches!(
                    v.result,
                    ObservationResult::Failed(_) | ObservationResult::Stopped { .. }
                ),
                Disposition::Finished(expected) => **expected == v,
            };
            if !matches {
                return Err(Issue::Corrupt);
            }
        }
        let finding = match v.result {
            ObservationResult::Produced(a) => Finding::Produced(a),
            ObservationResult::Checked { artifact, verdict } => {
                Finding::Checked { artifact, verdict }
            }
            ObservationResult::Stopped { cancel, dispatched } => Finding::Stopped {
                cancel: self.at(cancel),
                dispatched,
            },
            ObservationResult::Failed(f) => Finding::Failed(f),
        };
        Ok(Proof {
            source: v.source,
            attempt: self.at(v.attempt),
            subject: v.subject.map(|n| self.at(n)),
            actor: v.actor,
            effect: v.effect,
            finding,
        })
    }
    fn current(&self, w: &WorkId) -> Result<Artifact, Issue> {
        self.original(self.service.current(w)?)
    }
}
impl<R: Authority> Supervisor for Bound<R> {
    fn certify(&self, h: &Receipt, c: &Command) -> Result<Certificate, Issue> {
        self.service.certify(h, c)
    }
}

// 只核对接管前已存在的事实。后续控制不得补成原执行方先前声明的依据。
fn verify_result(
    x: &Settlement,
    obs: &Observation,
    history: &[Entry],
    view: &View<'_>,
) -> Result<(), Work> {
    let dispatch = x.dispatch.ok_or(Work::Mismatch)?;
    let after = match (&obs.result, x.subject) {
        (ObservationResult::Produced(a), None) if ledger::id(&a.id) && ledger::id(&a.version) => {
            dispatch
        }
        (ObservationResult::Checked { artifact, .. }, Some(n)) if matches!(history.get(n as usize).map(Entry::event), Some(Event::Reported(_, Finding::Produced(a))) if a==artifact) => {
            dispatch
        }
        (ObservationResult::Failed(_), _) => dispatch,
        (
            ObservationResult::Stopped {
                cancel,
                dispatched: true,
            },
            _,
        ) if Some(*cancel) == x.cancel => *cancel,
        _ => return Err(Work::Mismatch),
    };
    let source = &obs.source;
    if !view.admission().origins.contains(&source.origin)
        || source.position == 0
        || !ledger::id(&source.version)
    {
        return Err(Work::Mismatch);
    }
    let mut links = 0;
    for entry in history {
        let Event::Linked(l) = entry.event() else {
            continue;
        };
        links += 1;
        if l.source.origin != source.origin || l.source.position < source.position {
            continue;
        }
        if l.source != *source || l.step != x.step || entry.receipt().sequence() <= after {
            return Err(Work::Mismatch);
        }
        // 命中原交接。后续普通记录不改变该位置的资格。
        return Ok(());
    }
    if links == ledger::LINK_LIMIT {
        return Err(Work::Capacity);
    }
    Ok(())
}

fn guard_slot(
    book: &Ledger,
    settled: Option<&(u64, Disposition)>,
    history: &[Entry],
    next: &Link,
) -> Result<(), Work> {
    let Some((n, Disposition::Finished(obs))) = settled else {
        return Ok(());
    };
    let source = &obs.source;
    let Event::Attempted(a) = history[*n as usize].event() else {
        return Err(Work::History);
    };
    if book.has_position(source) {
        return Ok(());
    }
    if next.source == *source && next.step == a.step {
        return Ok(());
    }
    if next.source.origin == source.origin && next.source.position >= source.position {
        return Err(Work::Mismatch);
    }
    if book.remaining_links() <= 1 {
        return Err(Work::Capacity);
    }
    Ok(())
}

fn verify_pending(
    reader: &Bound<impl Authority>,
    history: &[Entry],
    view: &View<'_>,
) -> Result<Option<(u64, Disposition)>, Error> {
    let Progress::Pending(intent) = view.progress() else {
        return Ok(None);
    };
    let Event::Attempted(a) = history[intent.sequence() as usize].event() else {
        return Err(Work::History.into());
    };
    let x = reader.original(reader.service.settled(&reader.key, intent.sequence())?)?;
    let dispatch = history.iter().find_map(|e| match e.event() {
        Event::Controlled(c) if matches!(&c.command.action,Action::Dispatch(r) if r==intent) => {
            Some(e.receipt().sequence())
        }
        _ => None,
    });
    let cancel = match &view.lifecycle().phase {
        Phase::Cancelling(c) => Some(c.sequence()),
        _ => None,
    };
    if x.attempt != intent.sequence()
        || x.actor != a.actor
        || x.effect != a.effect
        || x.step != a.step
        || x.subject != a.subject.as_ref().map(Receipt::sequence)
        || x.dispatch != dispatch
        || x.cancel != cancel
        || (dispatch.is_none() && x.result != Disposition::NeverStarted)
    {
        return Err(Work::Mismatch.into());
    }
    if let Disposition::Finished(obs) = &x.result
        && (obs.attempt != x.attempt
            || obs.source.work != reader.key.work
            || obs.actor != x.actor
            || obs.subject != x.subject
            || obs.effect != x.effect)
    {
        return Err(Work::Mismatch.into());
    }
    if let Disposition::Finished(obs) = &x.result {
        verify_result(&x, obs, history, view)?;
    }
    // 已验证实际字段和长度。复制实际内容，释放适配器带来的额外容量。
    Ok(dispatch.map(|_| (x.attempt, x.result.clone())))
}
/// 有独占保管锁的单工作写者。释放不追加、不接管执行者，也不释放业务责任。
/// 每次提交使用同一受信服务，宿主仍须在读写前分别检查权限。
pub struct Writer<R> {
    book: Ledger,
    journal: Journal,
    source: Evidence<Bound<R>>,
    mark: Mark,
    fenced: bool,
}
impl<R: Authority> Writer<R> {
    /// 以独立保管的最新确认下界和已核对的静止末尾取得新写者。两处均为原私有目录。
    /// 先校验完整历史、原证和执行处置，再重新同步并复核控制。不能以此清除介质故障。
    /// 返回成功不证明过去收到了回执，也不允许重复交接。竞争时返回 Busy。
    pub fn open(
        key: &Key,
        floor: &Mark,
        expected: &Mark,
        data: &File,
        control: &File,
        authority: R,
    ) -> Result<Self, Error> {
        key.validate()?;
        if [floor, expected]
            .iter()
            .any(|x| x.work != key.work || x.ledger != key.ledger)
        {
            return Err(Store::Foreign.into());
        }
        let roots = Roots::acquire(data, control, Access::Resume)?;
        let pair = Pair::open(roots, Access::Resume)?;
        let index::Checked {
            mut book,
            mark,
            chain,
            stream,
            len,
        } = index::latest(&pair, key, Some(floor))?;
        if &mark != expected {
            return Err(Store::Stale.into());
        }
        if &authority.anchor(key)? != floor {
            return Err(Work::Mismatch.into());
        }
        let owner = book.binding().1.clone();
        let source = Evidence::new(Bound {
            service: authority,
            key: key.clone(),
            owner: owner.clone(),
            settled: Default::default(),
        });
        book.bind_replay(key, source.identity.clone())?;
        let h = book.history(&key.work)?;
        let head = h.last().ok_or(Work::History)?.receipt();
        let v = View::replay(head, h)?;
        if !matches!(
            v.lifecycle().phase,
            Phase::Running | Phase::Paused | Phase::Cancelling(_)
        ) {
            return Err(Work::Phase.into());
        }
        let reader = source.reader();
        reader.service.authorize(expected, h, None)?;
        if &reader.original(reader.service.admission(&key.work)?)? != v.admission() {
            return Err(Work::Mismatch.into());
        }
        book.verify_reports(head, &source)?;
        let settled = verify_pending(reader, h, &v)?;
        if let Some(s) = settled {
            reader.settled.set(s).map_err(|_| Work::History)?;
        }
        pair.resync().map_err(|_| Store::Unconfirmed)?;
        reader.service.authorize(expected, h, None)?;
        pair.stable()?;
        let journal = Journal {
            pair,
            key: key.clone(),
            owner,
            chain,
            stream,
            len,
            state: Status::Confirmed(expected.clone()),
        };
        Ok(Self {
            book,
            source,
            journal,
            mark,
            fenced: false,
        })
    }
    fn confirmed(&self) -> Result<&[Entry], Work> {
        self.book
            .history(&self.mark.work)?
            .get(..=self.mark.sequence as usize)
            .ok_or(Work::History)
    }
    /// 仅展示已核实的前缀。失信后不会发布未经确认的内存尾部。
    pub fn history(&self) -> &[Entry] {
        self.confirmed().unwrap_or_default()
    }
    /// 当前已核实位置。初值取自重新同步的精确末尾，不是旧操作的新回执。
    pub fn mark(&self) -> &Mark {
        &self.mark
    }
    /// 查本实例的历史回执。未命中不证明未执行，命中也不能重发。
    pub fn find(&self, op: &str) -> Option<Receipt> {
        self.book
            .find(op)
            .filter(|r| r.sequence() <= self.mark.sequence)
    }
    /// 追加一笔并同步。仅成功返回后由宿主独立保存新确认。紧邻交接仍须重新核权。
    /// 业务拒绝不新增记录。真实提交失败、回调展开或未获确认时停止新交接，
    /// 保留旧确认和执行责任；任何调用超时都不能证明原调用已停止。
    pub fn append(&mut self, expected: &Mark, change: Update) -> Result<Mark, Error> {
        if self.fenced {
            return Err(Store::Fenced.into());
        }
        if self.mark != *expected {
            return Err(Store::Stale.into());
        }
        self.fenced = true;
        let head = match self.register(change) {
            Ok(r) => r,
            Err(e) => {
                self.fenced = false;
                return Err(e);
            }
        };
        let Ack::Stored(m) = self.journal.append(&self.book, &head)? else {
            return Err(Store::Unconfirmed.into());
        };
        self.mark = m.clone();
        self.fenced = false;
        Ok(m)
    }
    fn register(&mut self, change: Update) -> Result<Receipt, Error> {
        let history = self.confirmed()?;
        self.source
            .reader()
            .service
            .authorize(&self.mark, history, Some(&change))?;
        let op = match &change {
            Update::Control(c) => &c.operation,
            Update::Attempt(a) => &a.operation,
            Update::Link(l) => &l.operation,
            Update::Report(r) => &r.operation,
        };
        if self.book.find(op).is_some() {
            return Err(Work::Conflict.into());
        }
        if let Update::Link(l) = &change {
            guard_slot(&self.book, self.source.reader().settled.get(), history, l)?
        }
        let head = history.last().ok_or(Work::History)?.receipt().clone();
        Ok(match change {
            Update::Control(c) => match self.book.control(&head, c, &self.source)? {
                Change::Applied(r) => r,
                Change::Recovered(_) => return Err(Work::Conflict.into()),
            },
            Update::Link(l) => self.book.link(&head, l)?,
            Update::Attempt(a) => self.book.attempt(&head, a, &self.source)?,
            Update::Report(r) => self.book.report(&head, r, &self.source)?,
        })
    }
}
