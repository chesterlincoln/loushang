//! 作者和获准读原件的宿主共用。只处理内存，不装载实现，不作产品准入。
use super::{MAX_BYTES, forbidden, valid, valid_description};
use crate::foundation::json::{self, Json, Kind, Limits};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

mod check;

/// 可编辑的作者输入，不代表审定结果。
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

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capability {
    pub id: String,
    pub abi: u32,
    pub implementation: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Implementation {
    pub id: String,
    pub operation: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Requirement {
    pub id: String,
    pub abi: u32,
}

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

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// files 使用逻辑资源名和完整正文。保留作者顺序，不补读路径。
pub fn pack(manifest: Manifest, files: &[(&str, &str)]) -> Result<Artifact, Error> {
    check::declarations(&manifest)?;
    let files = check::capture(&manifest.resources, files)?;
    let bundle = Bundle {
        bundle_version: 1,
        engine_api: 1,
        manifest,
        files,
    };
    let mut bytes = vec![0; MAX_BYTES];
    let mut writer = &mut bytes[..];
    if serde_json::to_writer(&mut writer, &bundle).is_err() {
        return fail("$", Reason::Limit);
    }
    let size = MAX_BYTES - writer.len();
    bytes.truncate(size);
    freeze(bundle, bytes, None)
}

fn freeze(bundle: Bundle, bytes: Vec<u8>, expected: Option<&Pin>) -> Result<Artifact, Error> {
    let manifest = bundle.manifest;
    let pin = Pin {
        id: manifest.id.clone(),
        release: manifest.release,
        sha256: hash(&bytes),
    };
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
        bytes,
        manifest,
        pin,
    })
}

/// None 仅作初检。复核已选原件必须给出独立保存的 Pin。
pub fn verify(bytes: &[u8], expected: Option<&Pin>) -> Result<Artifact, Error> {
    check::objects(bytes)?;
    let bundle: Bundle = serde_json::from_slice(bytes).map_err(|e| Error {
        at: format!("{}:{}", e.line(), e.column()),
        reason: Reason::Shape,
    })?;
    if bundle.bundle_version != 1 {
        return fail("bundle_version", Reason::Version);
    }
    if bundle.engine_api != 1 {
        return fail("engine_api", Reason::Version);
    }
    check::declarations(&bundle.manifest)?;
    check::contents(&bundle.manifest.resources, &bundle.files)?;
    freeze(bundle, bytes.to_vec(), expected)
}
