//! 仅由受信宿主使用。所有本地读取须先获准，结果不含任何外发授权。
use crate::hosting::{Error, Grant, Workspace, WorkspaceRoots, discovery::Discovery};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub struct Project {
    roots: WorkspaceRoots,
    request: String,
}

pub enum Profile {
    ReadOnly,
    Development,
}

pub struct Guide {
    text: String,
    digest: String,
}

impl Guide {
    pub fn source(&self) -> &'static str {
        GUIDE
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn digest(&self) -> &str {
        &self.digest
    }
}

const GUIDE: &str = "AGENTS.md";

impl Project {
    pub fn open(roots: &WorkspaceRoots, request: &str) -> Result<Self, Error> {
        if request.len() > 16 * 1024 {
            return Err(Error::Limit);
        }
        if request.trim().is_empty() || request.contains('\0') {
            return Err(Error::Denied);
        }
        let project = Self {
            roots: roots.clone(),
            request: request.to_owned(),
        };
        project.verify()?;
        Ok(project)
    }

    pub(super) fn verify(&self) -> Result<(), Error> {
        self.roots.verify()
    }

    pub fn request(&self) -> &str {
        &self.request
    }

    /// 本地显式读取。指令是待核实的项目资料，不能授权或更改任务。
    pub fn instructions(&self) -> Result<Guide, Error> {
        let grant = Grant {
            path: GUIDE.into(),
            writable: false,
        };
        let text = self.roots.workspace_files(vec![grant])?.read(GUIDE)?;
        let digest = format!("{:x}", Sha256::digest(text.as_bytes()));
        Ok(Guide { text, digest })
    }

    /// 仅在批准整项查找范围后调用，包括未跟踪、忽略和新增文件。
    pub fn analysis(&self, tree: &str, extensions: &[&str]) -> Result<Discovery, Error> {
        self.roots.discovery(tree, extensions)
    }

    /// 从宿主核准的已有文件中选择子集。只为已选项建立快照。
    pub fn files(
        &self,
        mode: Profile,
        approved: &[Grant],
        selected: Vec<Grant>,
    ) -> Result<Workspace, Error> {
        let rights = ceiling(approved)?;
        bounded(&selected)?;
        for grant in &selected {
            let write = rights.get(grant.path.as_str()).ok_or(Error::Denied)?;
            if grant.writable && (!write || matches!(mode, Profile::ReadOnly)) {
                return Err(Error::Denied);
            }
        }
        self.roots.workspace_files(selected)
    }
}

fn bounded(grants: &[Grant]) -> Result<(), Error> {
    if grants.len() > 64 || grants.iter().any(|grant| grant.path.len() > 512) {
        return Err(Error::Limit);
    }
    Ok(())
}

fn ceiling(approved: &[Grant]) -> Result<BTreeMap<&str, bool>, Error> {
    bounded(approved)?;
    let mut rights = BTreeMap::new();
    for grant in approved {
        if rights.insert(grant.path.as_str(), grant.writable).is_some() {
            return Err(Error::Denied);
        }
    }
    Ok(rights)
}
