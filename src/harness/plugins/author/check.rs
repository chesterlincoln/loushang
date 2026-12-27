use super::{Error, Manifest, Reason, Resource, fail};
use crate::harness::plugins::{MAX_TEXT_BYTES, digest, valid, valid_body, valid_description};
use std::collections::BTreeSet;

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
    limits(m)?;
    capabilities(m)?;
    bindings(m)?;
    resources(&m.resources)
}

fn limits(m: &Manifest) -> Result<(), Error> {
    let count = m.capabilities.len().saturating_add(m.resources.len());
    if count == 0 {
        return fail("manifest", Reason::Missing);
    }
    bounded(count, 32, "manifest")?;
    bounded(m.dependencies.len(), 16, "manifest.dependencies")?;
    bounded(m.implementations.len(), 32, "manifest.implementations")?;
    bounded(m.permissions.len(), 32, "manifest.permissions")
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
    permissions(m)
}

fn permissions(m: &Manifest) -> Result<(), Error> {
    let mut seen = BTreeSet::new();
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

// 出站只检查原文。入站逐项核对原件中的摘要，错误顺序与原始声明下标保持一致。
pub(super) fn contents<'a>(
    resources: &[Resource],
    files: impl ExactSizeIterator<Item = (&'a str, &'a str, Option<&'a str>)>,
) -> Result<(), Error> {
    bounded(files.len(), 32, "files")?;
    let mut seen = BTreeSet::new();
    for (i, (name, text, expected)) in files.enumerate() {
        let at = format!("files[{i}]");
        unique(&mut seen, name, &format!("{at}.name"))?;
        if !resources.iter().any(|r| r.name == name) {
            return fail(format!("{at}.name"), Reason::Undeclared);
        }
        body(text, expected, &at)?;
    }
    for (i, r) in resources.iter().enumerate() {
        if !seen.contains(r.name.as_str()) {
            return fail(format!("manifest.resources[{i}].name"), Reason::Missing);
        }
    }
    Ok(())
}

fn body(text: &str, expected: Option<&str>, at: &str) -> Result<(), Error> {
    bounded(text.len(), MAX_TEXT_BYTES, &format!("{at}.text"))?;
    if !valid_body(text) {
        return fail(format!("{at}.text"), Reason::Shape);
    }
    if expected.is_some_and(|hash| hash != digest(text.as_bytes())) {
        return fail(format!("{at}.sha256"), Reason::Digest);
    }
    Ok(())
}
