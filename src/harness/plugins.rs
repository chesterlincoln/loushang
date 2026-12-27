//! 会话声明、授权和路由。新装配使用 [Registry::prepare] 和 [Registry::publish]。
//! 成功整组发布后关闭旧单项写入口。执行权限仍由调用方逐次核验。
//! 独立保管安装选择及按号恢复用 [local::Store]。此操作不改变会话或授权。
pub mod assembly;
pub mod author;
pub mod composition;
pub mod instances;
pub mod local;
pub mod manifest;
pub mod resources;

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revision {
    pub id: String,
    pub digest: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contribution {
    pub name: String,
    pub description: String,
    pub operation: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u32,
    id: String,
    #[serde(default)]
    dependencies: Vec<String>,
    capabilities: Vec<Contribution>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    Invalid,
    Conflict,
    Dependency,
    Denied,
    Inactive,
    Stale,
    Io,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "plugin {self:?}")
    }
}
impl std::error::Error for Error {}

#[derive(Clone, Debug)]
pub struct Handle {
    generation: Uuid,
    name: String,
    revision: Revision,
}
// 解析结果与确切原件同寿命。已发布的候选和路由共享这一份不可变内容。
struct Snapshot {
    manifest: Manifest,
    _bytes: Box<[u8]>,
}

struct Installed {
    rev: Revision,
    data: Arc<Snapshot>,
    active: Option<Uuid>,
}

/// 单会话的受信装配入口。新建时支持手动注册。首次整组发布会永久切换管理模式。
pub struct Registry {
    published: BTreeSet<String>,
    installed: BTreeMap<String, Installed>,
    epoch: String,
    selected: Option<Vec<manifest::Candidate>>,
}

fn valid(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

const MAX_BYTES: usize = 65_536;
const MAX_TEXT_BYTES: usize = 32_768;
const MAX_PACKAGES: usize = 64;

fn forbidden(ch: char) -> bool {
    ch.is_control()
        || matches!(ch, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn valid_description(description: &str) -> bool {
    description.len() <= 512
        && !description.trim().is_empty()
        && !description.chars().any(forbidden)
}

fn valid_body(text: &str) -> bool {
    text.len() <= MAX_TEXT_BYTES
        && !text.trim().is_empty()
        && !text
            .chars()
            .any(|ch| !matches!(ch, '\n' | '\t') && forbidden(ch))
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

impl Manifest {
    // 两种入口共用字段约束，操作是否发布由 Registry 在安装或整组预检时判断。
    fn valid_fields(&self) -> bool {
        if self.version != 1
            || !valid(&self.id)
            || !(1..=32).contains(&self.capabilities.len())
            || self.dependencies.len() > 16
        {
            return false;
        }
        let mut seen = BTreeSet::new();
        for d in &self.dependencies {
            if d == &self.id || !valid(d) || !seen.insert(d) {
                return false;
            }
        }
        seen.clear();
        for c in &self.capabilities {
            if !valid(&c.name)
                || !valid(&c.operation)
                || !seen.insert(&c.name)
                || !valid_description(&c.description)
            {
                return false;
            }
        }
        true
    }

    fn revision(&self, bytes: &[u8]) -> Revision {
        Revision {
            id: self.id.clone(),
            digest: digest(bytes),
        }
    }
}

impl Registry {
    pub fn new(published: &[&str]) -> Result<Self, Error> {
        let operations: BTreeSet<_> = published.iter().map(|s| s.to_string()).collect();
        if operations.len() != published.len() || !operations.iter().all(|n| valid(n)) {
            return Err(Error::Invalid);
        }
        Ok(Self {
            published: operations,
            installed: BTreeMap::new(),
            epoch: Uuid::new_v4().to_string(),
            selected: None,
        })
    }
    fn manual_only(&self) -> Result<(), Error> {
        if self.selected.is_some() {
            Err(Error::Denied)
        } else {
            Ok(())
        }
    }

    /// 旧单文件注册。仅限宿主明确选取的受信路径，无自动重载。
    /// 整组发布后在访问路径前返回 [Error::Denied]。
    pub fn install_file(&mut self, path: impl AsRef<std::path::Path>) -> Result<Revision, Error> {
        self.manual_only()?;
        use rustix::fs::OFlags;
        use std::{
            fs::OpenOptions,
            io::Read,
            os::unix::fs::{MetadataExt, OpenOptionsExt},
        };
        let file = OpenOptions::new()
            .read(true)
            .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32)
            .open(path)
            .map_err(|_| Error::Io)?;
        let m = file.metadata().map_err(|_| Error::Io)?;
        if !m.is_file() || m.nlink() != 1 || m.len() > MAX_BYTES as u64 {
            return Err(Error::Invalid);
        }
        let mut json = String::new();
        file.take(MAX_BYTES as u64 + 1)
            .read_to_string(&mut json)
            .map_err(|_| Error::Invalid)?;
        self.install(&json)
    }
    /// 旧单项安装。与受检候选共用严格 v1 具名对象格式。
    pub fn install(&mut self, json: &str) -> Result<Revision, Error> {
        self.manual_only()?;
        if json.len() > MAX_BYTES || self.installed.len() >= MAX_PACKAGES {
            return Err(Error::Invalid);
        }
        let data = manifest::decode(json.as_bytes()).map_err(|_| Error::Invalid)?;
        if data
            .manifest
            .capabilities
            .iter()
            .any(|c| !self.published.contains(&c.operation))
        {
            return Err(Error::Invalid);
        }
        if self.installed.contains_key(&data.manifest.id) {
            return Err(Error::Conflict);
        }
        let rev = data.manifest.revision(json.as_bytes());
        self.installed.insert(
            data.manifest.id.clone(),
            Installed {
                rev: rev.clone(),
                data,
                active: None,
            },
        );
        self.invalidate_plans();
        Ok(rev)
    }
    fn lookup(&self, rev: &Revision) -> Result<&Installed, Error> {
        self.installed
            .get(&rev.id)
            .filter(|p| p.rev == *rev)
            .ok_or(Error::Stale)
    }
    pub fn inspect(&self, rev: &Revision) -> Result<&[Contribution], Error> {
        Ok(&self.lookup(rev)?.data.manifest.capabilities)
    }
    pub fn dependencies(&self, rev: &Revision) -> Result<&[String], Error> {
        Ok(&self.lookup(rev)?.data.manifest.dependencies)
    }
    pub fn active(&self) -> impl Iterator<Item = (&Revision, &Contribution)> {
        self.installed
            .values()
            .filter(|p| p.active.is_some())
            .flat_map(|p| {
                p.data
                    .manifest
                    .capabilities
                    .iter()
                    .map(move |c| (&p.rev, c))
            })
    }
    pub fn enable(&mut self, rev: &Revision, grants: &[&str]) -> Result<(), Error> {
        self.manual_only()?;
        let item = self.lookup(rev)?;
        if grants.iter().any(|g| {
            !item
                .data
                .manifest
                .capabilities
                .iter()
                .any(|c| c.operation == *g)
        }) {
            return Err(Error::Denied);
        }
        if item.active.is_some() {
            return Err(Error::Conflict);
        }
        if item
            .data
            .manifest
            .dependencies
            .iter()
            .any(|d| self.installed.get(d).and_then(|p| p.active).is_none())
        {
            return Err(Error::Dependency);
        }
        for c in &item.data.manifest.capabilities {
            if !grants.contains(&c.operation.as_str()) {
                return Err(Error::Denied);
            }
            if self.published.contains(&c.name) || self.bind(&c.name).is_ok() {
                return Err(Error::Conflict);
            }
        }
        self.installed.get_mut(&rev.id).ok_or(Error::Stale)?.active = Some(Uuid::new_v4());
        self.invalidate_plans();
        Ok(())
    }
    pub fn bind(&self, name: &str) -> Result<Handle, Error> {
        self.installed
            .values()
            .find_map(|p| {
                let generation = p.active?;
                p.data
                    .manifest
                    .capabilities
                    .iter()
                    .find(|c| c.name == name)
                    .map(|_| Handle {
                        generation,
                        name: name.into(),
                        revision: p.rev.clone(),
                    })
            })
            .ok_or(Error::Inactive)
    }
    pub fn resolve(&self, handle: &Handle) -> Result<&str, Error> {
        let p = self.lookup(&handle.revision)?;
        if p.active != Some(handle.generation) {
            return Err(Error::Stale);
        }
        p.data
            .manifest
            .capabilities
            .iter()
            .find(|c| c.name == handle.name)
            .map(|c| c.operation.as_str())
            .ok_or(Error::Inactive)
    }
    pub fn disable(&mut self, rev: &Revision) -> Result<(), Error> {
        self.manual_only()?;
        if self.lookup(rev)?.active.is_none() {
            return Err(Error::Inactive);
        }
        if self
            .installed
            .values()
            .any(|p| p.active.is_some() && p.data.manifest.dependencies.contains(&rev.id))
        {
            return Err(Error::Dependency);
        }
        self.installed.get_mut(&rev.id).ok_or(Error::Stale)?.active = None;
        self.invalidate_plans();
        Ok(())
    }
    pub fn remove(&mut self, rev: &Revision) -> Result<(), Error> {
        self.manual_only()?;
        if self.lookup(rev)?.active.is_some() {
            return Err(Error::Conflict);
        }
        self.installed.remove(&rev.id);
        self.invalidate_plans();
        Ok(())
    }
}
