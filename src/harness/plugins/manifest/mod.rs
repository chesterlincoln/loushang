//! 显式选择本地目录或内置声明，检查后用 [Registry::preview](super::Registry::preview)
//! 预览完整目标集。这里只处理不可信的声明数据，不安装、不授权、不执行。

mod directory;
mod preview;

pub use directory::Directory;

use super::{Contribution, MAX_BYTES, Manifest, Revision, Snapshot, valid};
use crate::foundation::json::{self, Json, Kind, Limits};
use std::io::ErrorKind;
use std::sync::Arc;

/// 下标从零起算，指向传入的候选顺序和各自的原声明顺序。
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// 目录路径不合规或候选文件名无效。
    Path,
    /// 目录超过 256 项，含非候选项。
    DirectoryLimit,
    /// 未列出的文件名。重新打开目录才能选择新增项。
    NotListed,
    /// 非普通文件或链接数不为一。
    UnsafeFile,
    /// 枚举出现重复项，或读取时发现文件变动。
    Changed,
    /// 文件系统或系统能力错误，保留分类，省去路径。
    Io(ErrorKind),
    /// 原件超过 65,536 字节。
    Bytes,
    /// 有界解码失败。
    Json(json::Error),
    /// 内置标签、声明结构或字段不合规。
    Schema,
    /// 格式版本不受支持。
    Version,
    /// 预检超过 64 包。
    PackageLimit,
    /// 同一来源的两个候选下标。
    DuplicateSource(usize, usize),
    /// 相同包 ID 的两个候选下标。
    DuplicateId(usize, usize),
    /// 请求未发布操作的候选及贡献下标。
    UnknownOperation(usize, usize),
    /// 占用宿主操作名的候选及贡献下标。
    ReservedName(usize, usize),
    /// 同名贡献双方，各为一对候选及贡献下标。
    NameConflict((usize, usize), (usize, usize)),
    /// 候选及缺失依赖的下标。补齐所有依赖后重新预检整组。
    Missing(usize, usize),
    /// 沿依赖边组成的候选下标环，末点重复首点。
    Cycle(Vec<usize>),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "manifest {self:?}")
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err.kind())
    }
}

impl From<rustix::io::Errno> for Error {
    fn from(err: rustix::io::Errno) -> Self {
        Self::from(std::io::Error::from(err))
    }
}

/// 宿主提供的来源定位信息，不能用作信任或执行凭证。
#[derive(PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Source {
    /// 宿主分配的唯一内置标签。
    Builtin(String),
    /// 目录标识与原文件名。宿主按需向获准用户展示标识对应的目录。
    Local { directory: String, name: String },
}

/// 已通过声明检查的冻结快照。独立于打开的目录和活动注册表。
pub struct Candidate {
    source: Source,
    revision: Revision,
    pub(super) data: Arc<Snapshot>,
}

impl Candidate {
    pub(super) fn resource(
        source: &Source,
        manifest: Manifest,
        bytes: &[u8],
    ) -> Result<Self, Error> {
        if !manifest.valid_fields() {
            return Err(Error::Schema);
        }
        let source = match source {
            Source::Builtin(tag) => Source::Builtin(tag.clone()),
            Source::Local { directory, name } => Source::Local {
                directory: directory.clone(),
                name: name.clone(),
            },
        };
        Ok(Self {
            source,
            revision: manifest.revision(bytes),
            data: Arc::new(Snapshot {
                manifest,
                _bytes: bytes.into(),
            }),
        })
    }

    /// 受信宿主提供编入的声明，标签与包 ID 同语法。
    pub fn builtin(label: &str, bytes: &[u8]) -> Result<Self, Error> {
        if !valid(label) {
            return Err(Error::Schema);
        }
        Self::parse(Source::Builtin(label.into()), bytes)
    }

    /// 清单格式版本。
    pub fn format_version(&self) -> u32 {
        self.data.manifest.version
    }

    /// 包 ID 与原始字节的 SHA-256。来源须另查。
    pub fn revision(&self) -> &Revision {
        &self.revision
    }

    /// 声明不能自行指定来源。
    pub fn source(&self) -> &Source {
        &self.source
    }

    /// 原声明顺序的必选包 ID。
    pub fn dependencies(&self) -> &[String] {
        &self.data.manifest.dependencies
    }

    /// 原声明顺序的请求，描述文字须按不可信文本处理。
    pub fn contributions(&self) -> &[Contribution] {
        &self.data.manifest.capabilities
    }

    fn parse(source: Source, bytes: &[u8]) -> Result<Self, Error> {
        let data = decode(bytes)?;
        Ok(Self {
            source,
            revision: data.manifest.revision(bytes),
            data,
        })
    }
}

pub(super) fn decode(bytes: &[u8]) -> Result<Arc<Snapshot>, Error> {
    if bytes.len() > MAX_BYTES {
        return Err(Error::Bytes);
    }
    let limits = Limits {
        bytes: MAX_BYTES,
        depth: 4,
        values: 160,
    };
    let doc = Json::decode(bytes, limits).map_err(Error::Json)?;
    // 全部入口要求具名对象及整数版本。
    let Kind::Object(fields) = doc.kind() else {
        return Err(Error::Schema);
    };
    for (key, value) in fields {
        match (key.as_str(), value.kind()) {
            ("version", Kind::Number(n)) if n == "1" => (),
            ("version", _) => return Err(Error::Version),
            ("capabilities", Kind::Array(items))
                if items.iter().all(|v| matches!(v.kind(), Kind::Object(_))) => {}
            ("id" | "dependencies", _) => (),
            _ => return Err(Error::Schema),
        }
    }
    let data: Manifest = serde_json::from_slice(bytes).map_err(|_| Error::Schema)?;
    if !data.valid_fields() {
        return Err(Error::Schema);
    }
    Ok(Arc::new(Snapshot {
        manifest: data,
        _bytes: bytes.into(),
    }))
}
