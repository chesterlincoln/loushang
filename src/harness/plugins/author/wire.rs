use super::{Bundle, Error, Reason, fail};
use crate::{
    foundation::json::{Json, Kind, Limits},
    harness::plugins::MAX_BYTES,
};

pub(super) fn decode(bytes: &[u8]) -> Result<Bundle, Error> {
    objects(bytes)?;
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
