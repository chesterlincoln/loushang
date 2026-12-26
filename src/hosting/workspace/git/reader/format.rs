//! Git byte formats accepted by the bounded local reader.
use super::*;

enum Reference<'a> {
    Commit(&'a str),
    Branch(&'a str),
}

fn reference(raw: &[u8]) -> R<Reference<'_>> {
    let line = std::str::from_utf8(raw.strip_suffix(b"\n").ok_or(Invalid)?).map_err(|_| Invalid)?;
    if line.contains(['\r', '\n']) {
        return Err(Invalid);
    }
    if let Some(path) = line.strip_prefix("ref: ") {
        if !path.starts_with("refs/") {
            return Err(Invalid);
        }
        let branch = path.strip_prefix("refs/heads/").ok_or(Unsupported)?;
        if !branch_allowed(branch) {
            return Err(Unsupported);
        }
        return Ok(Reference::Branch(path));
    }
    if object_id(line) {
        Ok(Reference::Commit(line))
    } else {
        Err(Invalid)
    }
}

// HEAD alone may authorize a read. Even a well-formed second symbolic
// record is outside our one-hop scope, regardless of its target's state.
pub(super) fn resolve_head(head: &[u8], read_once: impl FnOnce(&str) -> R<Vec<u8>>) -> R<String> {
    match reference(head)? {
        Reference::Commit(id) => Ok(id.into()),
        Reference::Branch(path) => match reference(&read_once(path)?)? {
            Reference::Commit(id) => Ok(id.into()),
            Reference::Branch(_) => Err(Unsupported),
        },
    }
}

// Validate all components before touching even the first refs directory.
// Keep W01's sensitive-name exclusions as an additional restriction.
fn branch_allowed(name: &str) -> bool {
    (1..=501).contains(&name.len())
        && name != "HEAD"
        && name.split('/').all(|part| {
            (1..=128).contains(&part.len())
                && !part.starts_with(['.', '-'])
                && !part.ends_with('.')
                && !part.to_ascii_lowercase().ends_with(".lock")
                && !part.contains("..")
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
        })
        && valid(name)
}
pub(super) fn object_id(oid: &str) -> bool {
    oid.len() == 40
        && oid.bytes().any(|b| b != b'0')
        && oid.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
fn component(name: &[u8]) -> bool {
    !matches!(name, b"" | b"." | b"..")
        && !name.eq_ignore_ascii_case(b".git")
        && !name.contains(&b'/')
        && !name.contains(&0)
}

fn take<'a>(raw: &mut &'a [u8], len: usize) -> R<&'a [u8]> {
    let (v, rest) = raw.split_at_checked(len).ok_or(Invalid)?;
    *raw = rest;
    Ok(v)
}
fn number(raw: &[u8]) -> R<u32> {
    Ok(u32::from_be_bytes(raw.try_into().map_err(|_| Invalid)?))
}
pub(super) fn index_entries(raw: &[u8], cancel: &Cancellation) -> R<BTreeMap<Vec<u8>, Blob>> {
    if raw.len() < 32 {
        return Err(Invalid);
    }
    let (mut body, checksum) = raw.split_at(raw.len() - 20);
    if &Sha1::digest(body)[..] != checksum || take(&mut body, 4)? != b"DIRC" {
        return Err(Invalid);
    }
    if number(take(&mut body, 4)?)? != 2 {
        return Err(Unsupported);
    }
    let count = number(take(&mut body, 4)?)?;
    let mut entries = BTreeMap::new();
    for _ in 0..count {
        check(cancel)?;
        let info = take(&mut body, 62)?;
        let executable = match number(&info[24..28])? {
            0o100644 => false,
            0o100755 => true,
            _ => return Err(Unsupported),
        };
        let id: [u8; 20] = info[40..60].try_into().map_err(|_| Invalid)?;
        let flags = u16::from_be_bytes([info[60], info[61]]) as usize;
        if flags >= 4095 {
            return Err(Unsupported);
        }
        let name = take(&mut body, flags)?;
        if id == [0; 20]
            || !name.split(|b| *b == b'/').all(component)
            || entries
                .last_key_value()
                .is_some_and(|(key, _): (&Vec<u8>, &Blob)| key.as_slice() >= name)
            || take(&mut body, 8 - (62 + flags) % 8)?
                .iter()
                .any(|b| *b != 0)
        {
            return Err(Invalid);
        }
        // A regular file must not also be an ancestor. Lexicographic order
        // puts ancestors first, but other names may separate the two entries.
        for (i, b) in name.iter().enumerate() {
            if *b == b'/' && entries.contains_key(&name[..i]) {
                return Err(Invalid);
            }
        }
        entries.insert(name.to_vec(), Blob { id, executable });
    }
    if !body.is_empty() {
        if take(&mut body, 4)? != b"TREE" {
            return Err(Unsupported);
        }
        let len = number(take(&mut body, 4)?)?;
        take(&mut body, len as usize)?;
        if !body.is_empty() {
            return Err(Unsupported);
        }
    }
    Ok(entries)
}

/// Only the root tree and framing are needed. Do not interpret author
/// identities, the message, encodings or embedded signatures.
pub(super) fn commit_tree<'a>(commit: &'a [u8], cancel: &Cancellation) -> R<&'a str> {
    let (line, rest) = commit.split_at_checked(46).ok_or(Invalid)?;
    let root = line
        .strip_prefix(b"tree ")
        .and_then(|v| v.strip_suffix(b"\n"))
        .ok_or(Invalid)?;
    let root = std::str::from_utf8(root).map_err(|_| Invalid)?;
    if !object_id(root) {
        return Err(Invalid);
    }
    let mut author = false;
    let mut committer = false;
    for header in rest.split_inclusive(|c| *c == b'\n') {
        check(cancel)?;
        if header == b"\n" {
            return if author && committer {
                Ok(root)
            } else {
                Err(Invalid)
            };
        }
        if header.contains(&0) || header.starts_with(b"tree ") {
            return Err(Invalid);
        }
        if header.starts_with(b"author ") {
            if author {
                return Err(Invalid);
            }
            author = true;
        }
        if header.starts_with(b"committer ") {
            if !author || committer {
                return Err(Invalid);
            }
            committer = true;
        }
    }
    Err(Invalid)
}

type Entry<'a> = (&'a [u8], [u8; 20]);

// For Git tree sorting a directory has an implicit trailing slash.
fn key(name: &[u8], directory: bool) -> impl Iterator<Item = u8> {
    name.iter().copied().chain(directory.then_some(b'/'))
}

pub(super) fn tree_entry<'a>(
    mut data: &'a [u8],
    target: &[u8],
    cancel: &Cancellation,
) -> R<Option<Entry<'a>>> {
    let mut seen = std::collections::BTreeSet::new();
    let mut previous = None;
    let mut found = None;
    while !data.is_empty() {
        check(cancel)?;
        let n = data.iter().position(|b| *b == 0).ok_or(Invalid)?;
        let header = &take(&mut data, n + 1)?[..n];
        let split = header.iter().position(|b| *b == b' ').ok_or(Invalid)?;
        let mode = &header[..split];
        let name = &header[split + 1..];
        let id: [u8; 20] = take(&mut data, 20)?.try_into().map_err(|_| Invalid)?;
        if id == [0; 20] || !component(name) || !seen.insert(name) {
            return Err(Invalid);
        }
        if !matches!(
            mode,
            b"40000" | b"100644" | b"100755" | b"120000" | b"160000"
        ) {
            return Err(Unsupported);
        }
        let directory = mode == b"40000";
        if let Some((last, is_dir)) = previous
            && !key(last, is_dir).cmp(key(name, directory)).is_lt()
        {
            return Err(Invalid);
        }
        previous = Some((name, directory));
        if name == target {
            found = Some((mode, id));
        }
    }
    Ok(found)
}
