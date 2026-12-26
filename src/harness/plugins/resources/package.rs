use super::super::{
    Contribution, MAX_BYTES, Manifest, forbidden,
    manifest::{Candidate, Directory, Error, Source},
    valid,
};
use super::{Info, Item, Kind};
use crate::foundation::json::{Json, Kind as Node, Limits};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::sync::Arc;

const MAX_TEXT_BYTES: usize = 32_768;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    resource_version: u32,
    id: String,
    #[serde(default)]
    dependencies: Vec<String>,
    resources: Vec<Text>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Text {
    name: String,
    kind: String,
    description: String,
    text: String,
}

pub(super) struct Body {
    pub name: String,
    pub kind: Kind,
    pub text: String,
}

pub(super) fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

// 先拒绝重复键和位置数组，保留整数版本的词法要求。具名字段完备性由 Document 核对。
fn decode(bytes: &[u8]) -> Result<Document, Error> {
    if bytes.len() > MAX_BYTES {
        return Err(Error::Bytes);
    }
    let doc = Json::decode(
        bytes,
        Limits {
            bytes: MAX_BYTES,
            depth: 4,
            values: 200,
        },
    )
    .map_err(Error::Json)?;
    let Node::Object(fields) = doc.kind() else {
        return Err(Error::Schema);
    };
    for (key, value) in fields {
        match (key.as_str(), value.kind()) {
            ("resource_version", Node::Number(n)) if n == "1" => (),
            ("resource_version", _) => return Err(Error::Version),
            ("resources", Node::Array(entries))
                if entries.iter().all(|v| matches!(v.kind(), Node::Object(_))) => {}
            ("dependencies" | "id", _) => (),
            _ => return Err(Error::Schema),
        }
    }
    serde_json::from_slice(bytes).map_err(|_| Error::Schema)
}

/// 已读取并核验的文本包。检查器须事先获准读取原件，候选仅公开元数据。
pub struct Package {
    pub(super) info: Info,
    pub(super) candidate: Candidate,
    pub(super) bodies: Arc<[Body]>,
}

impl Package {
    /// 只读显式打开的专用目录中已列出的单名，不接受包内路径。
    pub fn local(directory: &Directory, name: &str) -> Result<Self, Error> {
        let (source, bytes) = directory.read_selected(name)?;
        Self::parse(source, &bytes)
    }

    /// 宿主编入的原件。标签由宿主提供，语法同包 ID。
    pub fn builtin(label: &str, bytes: &[u8]) -> Result<Self, Error> {
        if !valid(label) {
            return Err(Error::Schema);
        }
        Self::parse(Source::Builtin(label.into()), bytes)
    }

    pub fn info(&self) -> &Info {
        &self.info
    }

    fn parse(source: Source, bytes: &[u8]) -> Result<Self, Error> {
        let data = decode(bytes)?;
        let mut items = Vec::with_capacity(data.resources.len());
        let mut capabilities = Vec::with_capacity(data.resources.len());
        let mut bodies = Vec::with_capacity(data.resources.len());
        for entry in data.resources {
            let kind = match entry.kind.as_str() {
                "prompt" => Kind::Prompt,
                "skill" => Kind::Skill,
                _ => return Err(Error::Schema),
            };
            if entry.text.len() > MAX_TEXT_BYTES
                || entry.text.trim().is_empty()
                || entry
                    .text
                    .chars()
                    .any(|ch| !matches!(ch, '\n' | '\t') && forbidden(ch))
            {
                return Err(Error::Schema);
            }
            capabilities.push(Contribution {
                name: entry.name.clone(),
                description: entry.description.clone(),
                operation: kind.operation().into(),
            });
            items.push(Item {
                name: entry.name.clone(),
                description: entry.description,
                kind,
                bytes: entry.text.len(),
                digest: digest(&entry.text),
            });
            bodies.push(Body {
                name: entry.name,
                kind,
                text: entry.text,
            });
        }
        // 单向的私有装配投影。沿用清单的 ID、说明及数量约束，修订始终覆盖完整原件。
        let manifest = Manifest {
            version: data.resource_version,
            id: data.id,
            dependencies: data.dependencies.clone(),
            capabilities,
        };
        let candidate = Candidate::resource(&source, manifest, bytes)?;
        let info = Info {
            source,
            revision: candidate.revision().clone(),
            dependencies: data.dependencies,
            items,
        };
        Ok(Self {
            candidate,
            info,
            bodies: bodies.into(),
        })
    }
}
