use super::*;
use std::collections::BTreeSet;

// serde 的 struct 可按位置解码。先检所有具名对象，错误只取固定字段和序号。
pub(super) fn objects(bytes: &[u8]) -> Result<(), Error> {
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

fn bounded(n: usize, max: usize, at: &str) -> Result<(), Error> {
    if n > max {
        return fail(at, Reason::Limit);
    }
    Ok(())
}

pub(super) fn declarations(m: &Manifest) -> Result<(), Error> {
    if !valid(&m.id) {
        return fail("manifest.id", Reason::Shape);
    }
    if m.release == 0 {
        return fail("manifest.release", Reason::Version);
    }
    let count = m.capabilities.len().saturating_add(m.resources.len());
    if count == 0 {
        return fail("manifest", Reason::Missing);
    }
    bounded(count, 32, "manifest")?;
    bounded(m.dependencies.len(), 16, "manifest.dependencies")?;
    bounded(m.implementations.len(), 32, "manifest.implementations")?;
    bounded(m.permissions.len(), 32, "manifest.permissions")?;
    capabilities(m)?;
    bindings(m)?;
    resources(&m.resources)
}

fn capability<'a>(
    seen: &mut BTreeSet<&'a str>,
    id: &'a str,
    abi: u32,
    at: &str,
) -> Result<(), Error> {
    if id.len() > 129
        || !id
            .split_once('.')
            .is_some_and(|(owner, name)| valid(owner) && valid(name))
    {
        return fail(format!("{at}.id"), Reason::Shape);
    }
    if abi != 1 {
        return fail(format!("{at}.abi"), Reason::Version);
    }
    if !seen.insert(id) {
        return fail(format!("{at}.id"), Reason::Conflict);
    }
    Ok(())
}

fn capabilities(m: &Manifest) -> Result<(), Error> {
    let mut seen = BTreeSet::new();
    for (i, c) in m.capabilities.iter().enumerate() {
        let at = format!("manifest.capabilities[{i}]");
        capability(&mut seen, &c.id, c.abi, &at)?;
        if !m.implementations.iter().any(|p| p.id == c.implementation) {
            return fail(format!("{at}.implementation"), Reason::Missing);
        }
    }
    for (i, d) in m.dependencies.iter().enumerate() {
        capability(
            &mut seen,
            &d.id,
            d.abi,
            &format!("manifest.dependencies[{i}]"),
        )?;
    }
    Ok(())
}

fn unique<'a>(seen: &mut BTreeSet<&'a str>, id: &'a str, at: &str) -> Result<(), Error> {
    if !valid(id) {
        return fail(at, Reason::Shape);
    }
    if !seen.insert(id) {
        return fail(at, Reason::Conflict);
    }
    Ok(())
}

fn bindings(m: &Manifest) -> Result<(), Error> {
    let mut seen = BTreeSet::new();
    for (i, p) in m.implementations.iter().enumerate() {
        let at = format!("manifest.implementations[{i}]");
        unique(&mut seen, &p.id, &format!("{at}.id"))?;
        if !m.capabilities.iter().any(|c| c.implementation == p.id) {
            return fail(format!("{at}.id"), Reason::Undeclared);
        }
        if !m.permissions.contains(&p.operation) {
            return fail(format!("{at}.operation"), Reason::Missing);
        }
    }
    seen.clear();
    for (i, permission) in m.permissions.iter().enumerate() {
        let at = format!("manifest.permissions[{i}]");
        unique(&mut seen, permission, &at)?;
        if !m.implementations.iter().any(|p| &p.operation == permission) {
            return fail(at, Reason::Undeclared);
        }
    }
    Ok(())
}

fn resources(entries: &[Resource]) -> Result<(), Error> {
    let mut seen = BTreeSet::new();
    for (i, r) in entries.iter().enumerate() {
        let at = format!("manifest.resources[{i}]");
        unique(&mut seen, &r.name, &format!("{at}.name"))?;
        if !matches!(r.kind.as_str(), "prompt" | "skill") {
            return fail(format!("{at}.kind"), Reason::Unsupported);
        }
        if !valid_description(&r.description) {
            return fail(format!("{at}.description"), Reason::Shape);
        }
    }
    Ok(())
}

const MAX_TEXT: usize = 32768;

fn file_text(text: &str, at: &str) -> Result<(), Error> {
    bounded(text.len(), MAX_TEXT, at)?;
    if text.trim().is_empty()
        || text
            .chars()
            .any(|c| !matches!(c, '\n' | '\t') && forbidden(c))
    {
        return fail(at, Reason::Shape);
    }
    Ok(())
}

pub(super) fn capture(resources: &[Resource], files: &[(&str, &str)]) -> Result<Vec<File>, Error> {
    bounded(files.len(), 32, "files")?;
    let mut total = 0;
    let mut out = Vec::new();
    for (i, &(name, text)) in files.iter().enumerate() {
        if !valid(name) {
            return fail(format!("files[{i}].name"), Reason::Shape);
        }
        bounded(text.len(), MAX_TEXT, &format!("files[{i}].text"))?;
        total += text.len();
        bounded(total, MAX_BYTES, "$")?;
        out.push(File {
            name: name.into(),
            text: text.into(),
            sha256: hash(text.as_bytes()),
        });
    }
    contents(resources, &out)?;
    Ok(out)
}

pub(super) fn contents(resources: &[Resource], files: &[File]) -> Result<(), Error> {
    bounded(files.len(), 32, "files")?;
    let mut seen = BTreeSet::new();
    for (i, file) in files.iter().enumerate() {
        let at = format!("files[{i}]");
        unique(&mut seen, &file.name, &format!("{at}.name"))?;
        if !resources.iter().any(|r| r.name == file.name) {
            return fail(format!("{at}.name"), Reason::Undeclared);
        }
        file_text(&file.text, &format!("{at}.text"))?;
        if file.sha256 != hash(file.text.as_bytes()) {
            return fail(format!("{at}.sha256"), Reason::Digest);
        }
    }
    for (i, r) in resources.iter().enumerate() {
        if !seen.contains(r.name.as_str()) {
            return fail(format!("manifest.resources[{i}].name"), Reason::Missing);
        }
    }
    Ok(())
}
