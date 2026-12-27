//! 用 [pack] 在内存制包，用 [verify] 离线核对独立来件。校验不加载实现，也不产生安装、授权或选用凭据。
//! 先获准读完整原件，限读后交给 [verify]；复核须提供独立保管的 [Pin]。
use super::digest;
use crate::foundation::json;
use serde::{Deserialize, Serialize};

mod check;
mod wire;

/// 静态声明。自行构造或反序列化此类型不能替代 [verify]。
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub id: String,
    pub release: u32,
    pub capabilities: Vec<Capability>,
    pub implementations: Vec<Implementation>,
    pub resources: Vec<Resource>,
    pub dependencies: Vec<Requirement>,
    pub permissions: Vec<String>,
}

/// 按 owner.name 标识一项能力，引用同包实现。
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capability {
    pub id: String,
    pub abi: u32,
    pub implementation: String,
}

/// 同包实现标识和请求的宿主操作，不含代码或执行路径。
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Implementation {
    pub id: String,
    pub operation: String,
}

/// 对外部能力的明确依赖，不传递权限。
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Requirement {
    pub id: String,
    pub abi: u32,
}

/// 资源名对应同名正文，说明与正文均不可信。
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resource {
    pub name: String,
    pub kind: String,
    pub description: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bundle {
    bundle_version: u32,
    engine_api: u32,
    manifest: Manifest,
    files: Vec<File>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: String,
    sha256: String,
    text: String,
}

/// 经独立渠道保存的预期身份。摘要针对完整原件，不包含在包内。
pub struct Pin {
    pub id: String,
    pub release: u32,
    pub sha256: String,
}

/// 只证明静态一致。原件含完整正文，只能交给获准接触原件的调用方。
pub struct Artifact {
    bytes: Vec<u8>,
    manifest: Manifest,
    pin: Pin,
}

impl Artifact {
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }
    pub fn pin(&self) -> &Pin {
        &self.pin
    }
}

#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reason {
    Json(json::Error),
    Shape,
    Limit,
    Version,
    Conflict,
    Missing,
    Unsupported,
    Undeclared,
    Digest,
}

/// 位置只含固定字段、下标、原件标记或行列，不回显来源与输入。
#[derive(Debug)]
pub struct Error {
    pub at: String,
    pub reason: Reason,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {:?}", self.at, self.reason)
    }
}
impl std::error::Error for Error {}

fn fail<T>(at: impl Into<String>, reason: Reason) -> Result<T, Error> {
    Err(Error {
        at: at.into(),
        reason,
    })
}

/// 按声明和输入顺序生成单一自含包。每个文件是逻辑资源名与完整 UTF-8 正文。
/// 不读取路径、不安装。将原件与预期 [Pin] 分开交付，失败不返回半成品。
pub fn pack(manifest: Manifest, files: &[(&str, &str)]) -> Result<Artifact, Error> {
    check::declarations(&manifest)?;
    check::contents(
        &manifest.resources,
        files.iter().map(|&(name, text)| (name, text, None)),
    )?;
    let bundle = wire::build(manifest, files)?;
    let bytes = wire::encode(&bundle)?;
    let pin = Pin::new(&bundle.manifest, &bytes);
    Ok(Artifact {
        bytes,
        manifest: bundle.manifest,
        pin,
    })
}

impl Pin {
    fn new(manifest: &Manifest, bytes: &[u8]) -> Self {
        Self {
            id: manifest.id.clone(),
            release: manifest.release,
            sha256: digest(bytes),
        }
    }
}

/// None 仅作初检。先将完整原件限在 65,536 字节以内，禁止传入截断前缀。
/// 复核已选原件必须给出独立保存的 Pin，整包摘要包含空白和原始转义。
pub fn verify(bytes: &[u8], expected: Option<&Pin>) -> Result<Artifact, Error> {
    let bundle = wire::decode(bytes)?;
    check::declarations(&bundle.manifest)?;
    let entries = bundle.files.iter().map(|file| {
        (
            file.name.as_str(),
            file.text.as_str(),
            Some(file.sha256.as_str()),
        )
    });
    check::contents(&bundle.manifest.resources, entries)?;
    let manifest = bundle.manifest;
    let pin = Pin::new(&manifest, bytes);
    if let Some(want) = expected {
        if want.id != pin.id {
            return fail("manifest.id", Reason::Conflict);
        }
        if want.release != pin.release {
            return fail("manifest.release", Reason::Version);
        }
        if want.sha256 != pin.sha256 {
            return fail("pin.sha256", Reason::Digest);
        }
    }
    Ok(Artifact {
        bytes: bytes.to_vec(),
        manifest,
        pin,
    })
}
