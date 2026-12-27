//! 保管离线安装记录和不可变原件。安装不启用，不继承批准。宿主独占管理目录，先核调用权限、来源和预期，再交入完整原件。
use super::{
    MAX_BYTES,
    author::{Artifact, Pin, verify},
    digest, valid,
};
use std::path::Path;

mod disk;
mod ledger;
use disk::Disk;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Install,
    Update,
    Repair,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Package { at: String },
    Stale,
    AlreadyInstalled,
    Missing,
    WrongSource,
    WrongRevision,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub product: String,
    pub workspace: String,
    pub operation: String,
    pub action: Action,
    pub expected: u64,
    pub source: String,
    pub id: String,
    pub release: u32,
    pub sha256: String,
    pub observed: String,
    pub outcome: Result<u64, Refusal>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Scope,
    Conflict,
    Busy,
    Full,
    Unavailable,
    Damaged,
    NoCommit,
    Uncertain,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "installation {self:?}")
    }
}
impl std::error::Error for Error {}

/// 独占一个产品工作区的私有目录。用完即释放，遇 Uncertain 须释放后重新独占打开。
pub struct Store {
    disk: Disk,
    product: String,
    workspace: String,
}

fn check(token: &str) -> Result<(), Error> {
    if (1..=64).contains(&token.len())
        && token
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
    {
        Ok(())
    } else {
        Err(Error::Invalid)
    }
}

fn revision(rows: &[Receipt]) -> u64 {
    rows.iter()
        .rev()
        .find_map(|r| r.outcome.as_ref().ok())
        .copied()
        .unwrap_or(0)
}

fn current<'a>(rows: &'a [Receipt], id: &str) -> Option<&'a Receipt> {
    rows.iter().rev().find(|r| r.id == id && r.outcome.is_ok())
}

impl Store {
    fn bind(root: &Path, product: &str, workspace: &str) -> Result<Self, Error> {
        check(product)?;
        check(workspace)?;
        Ok(Self {
            disk: Disk::lock(root)?,
            product: product.into(),
            workspace: workspace.into(),
        })
    }

    /// 仅限宿主新分配的空目录。缺失的旧记录不能走此入口重建。
    pub fn create(root: &Path, product: &str, workspace: &str) -> Result<Self, Error> {
        let mut store = Self::bind(root, product, workspace)?;
        store.disk.require_empty()?;
        store.save(&[])?;
        Ok(store)
    }

    /// 以原先保管的映射重开已有库，缺失、错域或记录损坏均停止。
    pub fn open(root: &Path, product: &str, workspace: &str) -> Result<Self, Error> {
        let store = Self::bind(root, product, workspace)?;
        store.rows()?;
        Ok(store)
    }

    fn rows(&self) -> Result<Vec<Receipt>, Error> {
        ledger::decode(&self.disk.index()?, &self.product, &self.workspace)
    }

    fn save(&mut self, rows: &[Receipt]) -> Result<(), Error> {
        let index = ledger::encode(&self.product, &self.workspace, rows)?;
        self.disk.commit(&index)
    }

    pub fn revision(&self) -> Result<u64, Error> {
        Ok(revision(&self.rows()?))
    }

    /// 当前成功选择，不证明原件仍可用。读取时须再调用 read。
    pub fn selected(&self, id: &str) -> Result<Option<Receipt>, Error> {
        if !valid(id) {
            return Err(Error::Invalid);
        }
        Ok(current(&self.rows()?, id).cloned())
    }

    /// 只查该号的历史。丢失响应后须用 confirm 核对原请求，查到同号不足以认领。
    pub fn lookup(&self, operation: &str) -> Result<Option<Receipt>, Error> {
        check(operation)?;
        Ok(self.rows()?.into_iter().find(|r| r.operation == operation))
    }

    /// 仅凭本库已提交的操作定位，历史回执仍指向当时的版本。
    pub fn read(&self, operation: &str) -> Result<Artifact, Error> {
        let row = self.lookup(operation)?.ok_or(Error::NoCommit)?;
        let pin = Pin {
            id: row.id,
            release: row.release,
            sha256: row.sha256,
        };
        let bytes = self
            .disk
            .content(row.outcome.map_err(|_| Error::NoCommit)?)?;
        verify(&bytes, Some(&pin)).map_err(|_| Error::Damaged)
    }

    fn request(
        &self,
        operation: &str,
        action: Action,
        expected: u64,
        source: &str,
        pin: &Pin,
        bytes: &[u8],
    ) -> Result<Receipt, Error> {
        check_request(operation, source, pin, bytes.len())?;
        Ok(Receipt {
            product: self.product.clone(),
            workspace: self.workspace.clone(),
            operation: operation.into(),
            action,
            expected,
            source: source.into(),
            id: pin.id.clone(),
            release: pin.release,
            sha256: pin.sha256.clone(),
            observed: digest(bytes),
            outcome: Ok(0),
        })
    }

    /// 以宿主另存的原作用域重开后核对。原来件不可用时停止，禁止改用现有源文件。
    /// None 表示没有终局。Conflict 表示同号异参。均不提交、不修复。
    pub fn confirm(
        &self,
        operation: &str,
        action: Action,
        expected: u64,
        source: &str,
        pin: &Pin,
        bytes: &[u8],
    ) -> Result<Option<Receipt>, Error> {
        let request = self.request(operation, action, expected, source, pin, bytes)?;
        recorded(&self.rows()?, request)
    }

    /// 先看外层调用结果，再看回执中的终局。重送必须是完全相同的命令。
    pub fn apply(
        &mut self,
        operation: &str,
        action: Action,
        expected: u64,
        source: &str,
        pin: &Pin,
        bytes: &[u8],
    ) -> Result<Receipt, Error> {
        let mut row = self.request(operation, action, expected, source, pin, bytes)?;
        let mut rows = self.rows()?;
        if let Some(saved) = recorded(&rows, row.clone())? {
            return Ok(saved);
        }
        if rows.len() >= ledger::LIMIT {
            return Err(Error::Full);
        }
        row.outcome = decide(&rows, &row, || {
            verify(bytes, Some(pin))
                .map(|_| ())
                .map_err(|e| Refusal::Package { at: e.at })
        });
        if let Ok(next) = row.outcome {
            self.disk.stage(next, bytes)?;
        }
        rows.push(row.clone());
        self.save(&rows)?;
        Ok(row)
    }
}

// 终局由此库提供。其余各项均须来自原请求，包含独立预期和实收摘要。
fn recorded(rows: &[Receipt], mut request: Receipt) -> Result<Option<Receipt>, Error> {
    let Some(old) = rows.iter().find(|r| r.operation == request.operation) else {
        return Ok(None);
    };
    request.outcome = old.outcome.clone();
    if old != &request {
        return Err(Error::Conflict);
    }
    Ok(Some(request))
}

fn check_request(operation: &str, source: &str, pin: &Pin, length: usize) -> Result<(), Error> {
    check(operation)?;
    check(source)?;
    if !valid(&pin.id) || pin.release == 0 || length > MAX_BYTES || !sha(&pin.sha256) {
        return Err(Error::Invalid);
    }
    Ok(())
}

fn decide(
    rows: &[Receipt],
    row: &Receipt,
    verify_package: impl FnOnce() -> Result<(), Refusal>,
) -> Result<u64, Refusal> {
    let latest = revision(rows);
    if row.expected != latest {
        return Err(Refusal::Stale);
    }
    verify_package()?;
    placement(current(rows, &row.id), row)?;
    Ok(latest + 1)
}

fn placement(old: Option<&Receipt>, row: &Receipt) -> Result<(), Refusal> {
    match (row.action, old) {
        (Action::Install, None) => {}
        (Action::Install, Some(_)) => return Err(Refusal::AlreadyInstalled),
        (_, None) => return Err(Refusal::Missing),
        (_, Some(old)) if old.source != row.source => return Err(Refusal::WrongSource),
        (Action::Update, Some(old)) if row.release > old.release => {}
        (Action::Repair, Some(old)) if row.release == old.release && row.sha256 == old.sha256 => {}
        _ => return Err(Refusal::WrongRevision),
    }
    Ok(())
}

fn sha(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
