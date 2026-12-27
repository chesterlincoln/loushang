use super::{Bundle, Error, File, Manifest, Reason, digest, fail};
use crate::{
    foundation::json::{Json, Kind, Limits},
    harness::plugins::MAX_BYTES,
};

const BUNDLE_VERSION: u32 = 1;
const ENGINE_API: u32 = 1;

// 文件数和单项长度已受限。先限制正文副本总量，编码时还要计入说明、摘要和转义。
pub(super) fn build(manifest: Manifest, files: &[(&str, &str)]) -> Result<Bundle, Error> {
    if files.iter().map(|(_, text)| text.len()).sum::<usize>() > MAX_BYTES {
        return fail("$", Reason::Limit);
    }
    let files = files
        .iter()
        .map(|&(name, text)| File {
            name: name.into(),
            sha256: digest(text.as_bytes()),
            text: text.into(),
        })
        .collect();
    Ok(Bundle {
        bundle_version: BUNDLE_VERSION,
        engine_api: ENGINE_API,
        manifest,
        files,
    })
}

pub(super) fn encode(bundle: &Bundle) -> Result<Vec<u8>, Error> {
    // 所有字段均为具体可编码值。固定切片写满时丢弃已写前缀。
    let mut bytes = vec![0; MAX_BYTES];
    let mut writer = &mut bytes[..];
    if serde_json::to_writer(&mut writer, bundle).is_err() {
        return fail("$", Reason::Limit);
    }
    let length = MAX_BYTES - writer.len();
    bytes.truncate(length);
    bytes.shrink_to_fit();
    Ok(bytes)
}

pub(super) fn decode(bytes: &[u8]) -> Result<Bundle, Error> {
    objects(bytes)?;
    let bundle: Bundle = serde_json::from_slice(bytes).map_err(|e| Error {
        at: format!("{}:{}", e.line(), e.column()),
        reason: Reason::Shape,
    })?;
    if bundle.bundle_version != BUNDLE_VERSION {
        return fail("bundle_version", Reason::Version);
    }
    if bundle.engine_api != ENGINE_API {
        return fail("engine_api", Reason::Version);
    }
    Ok(bundle)
}

// serde 的 struct 可按位置解码。先检所有具名对象，错误只取固定字段和序号。
fn objects(bytes: &[u8]) -> Result<(), Error> {
    let doc = Json::decode(
        bytes,
        Limits {
            bytes: MAX_BYTES,
            depth: 5,
            values: 1024,
        },
    )
    .map_err(|e| Error {
        at: "$".into(),
        reason: Reason::Json(e),
    })?;
    let Kind::Object(root) = doc.kind() else {
        return fail("$", Reason::Shape);
    };
    for (key, value) in root {
        match key.as_str() {
            "manifest" => manifest_objects(value)?,
            "files" => rows(value, "files")?,
            _ => (),
        }
    }
    Ok(())
}

fn manifest_objects(value: &Json) -> Result<(), Error> {
    let Kind::Object(fields) = value.kind() else {
        return fail("manifest", Reason::Shape);
    };
    for (key, value) in fields {
        if matches!(
            key.as_str(),
            "capabilities" | "implementations" | "resources" | "dependencies"
        ) {
            rows(value, &format!("manifest.{key}"))?;
        }
    }
    Ok(())
}

fn rows(value: &Json, at: &str) -> Result<(), Error> {
    let Kind::Array(items) = value.kind() else {
        return fail(at, Reason::Shape);
    };
    for (i, item) in items.iter().enumerate() {
        if !matches!(item.kind(), Kind::Object(_)) {
            return fail(format!("{at}[{i}]"), Reason::Shape);
        }
    }
    Ok(())
}
