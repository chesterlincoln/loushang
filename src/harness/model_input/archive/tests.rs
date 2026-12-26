use super::*;
use sha2::{Digest, Sha256};

// Test private byte codec independently of the SDK.
fn pair(id: &str, logical: &[u8], prepared: &[u8]) -> Projection {
    Projection {
        id: id.into(),
        number: 1,
        logical: logical.to_vec(),
        prepared: prepared.to_vec(),
        logical_digest: Sha256::digest(logical).into(),
        prepared_digest: Sha256::digest(prepared).into(),
    }
}

const SOURCE: Id = [1; 32];
const SITE: Id = [2; 32];

fn first() -> Vec<u8> {
    let mut archive = Archive::new(SOURCE).unwrap();
    let at = archive.append(SITE, &pair("a", b"true", b"false")).unwrap();
    archive.batch(at).unwrap().to_owned()
}

fn reject(bytes: &[u8]) {
    // Recompute the entire outer seal so a check of just the chain cannot
    // hide a missing check of the inner format.
    let at = wire::next(wire::origin(SOURCE), bytes);
    assert_eq!(
        Archive::restore(SOURCE, at, [bytes]).unwrap_err(),
        Error::Corrupt
    );
}

#[test]
fn version_length_kind_and_parent_are_independently_checked() {
    let bytes = first();
    for n in 0..bytes.len() {
        reject(&bytes[..n]);
    }
    // Magic, predecessor, sampling site, attempt, id length and one byte id.
    let root = 5 + 32 + 32 + 1 + 1 + 1;
    let leaves = root + 80;
    for i in [
        4,
        5,
        69,
        70,
        root,
        root + 4,
        root + 8,
        root + 40,
        leaves,
        leaves + 1,
        leaves + 3,
    ] {
        let mut raw = bytes.clone();
        raw[i] ^= 0xff;
        reject(&raw);
    }
    for extra in [
        &[0, 0, 0][..],         // empty
        &[0, 1, 0, b'q'],       // orphan
        &[1, 4, 0, 2, 0, 0, 0], // self
        &[1, 4, 0, 3, 0, 0, 0], // future
        &[2, 4, 0, 0, 0, 0, 0], // wrong kind
        &[4, 4, 0, 0, 0, 0, 0], // excessive depth
        &[1, 3, 0, 0, 0, 0],    // partial reference
    ] {
        reject(&[bytes.as_slice(), extra].concat());
    }
}

#[test]
fn growth_budgets_are_inclusive_and_leave_the_path_unchanged() {
    let near = Budget {
        encoded: MAX_ENCODED - MAX_BATCH,
        decoded: MAX_DECODED - 1,
    };
    let at = near.extend(MAX_BATCH, 1).unwrap();
    assert_eq!((at.encoded, at.decoded), (MAX_ENCODED, MAX_DECODED));
    for result in [
        near.extend(MAX_BATCH + 1, 0),
        near.extend(0, 2),
        at.extend(1, 0),
        at.extend(0, 1),
        Budget::default().extend(MAX_BATCH + 1, 0),
    ] {
        assert!(matches!(result, Err(Error::Limit)));
    }
    let mut archive = Archive::new(SOURCE).unwrap();
    let p = pair("a", b"true", b"false");
    let first = archive.append(SITE, &p).unwrap();
    let q = pair("b", b"null", b"12");
    for budget in [
        Budget {
            encoded: MAX_ENCODED - 1,
            decoded: 9,
        },
        Budget {
            encoded: 1000,
            decoded: MAX_DECODED - 5,
        },
    ] {
        archive.budget = budget;
        assert_eq!(archive.append([3; 32], &q), Err(Error::Limit));
        assert_eq!(archive.checkpoint(), first);
        assert_eq!(archive.index.spans.len(), 2);
        assert_eq!(archive.read(first).unwrap().input().logical(), p.logical());
    }
    archive.budget = Budget {
        encoded: archive.batch(first).unwrap().len(),
        decoded: 9,
    };
    assert_eq!(archive.append([3; 32], &q).unwrap().count, 2);
}

#[test]
fn worst_case_leaf_alignment_and_variable_escape_runs() {
    let mut data = String::from("[");
    for i in 0..4000 {
        if i != 0 {
            data.push(',');
        }
        data.push_str(
            &serde_json::to_string(&format!("{}\"{}", "\\".repeat(i % 4), "界".repeat(2731)))
                .unwrap(),
        );
    }
    data.push(']');
    let mut archive = Archive::new(SOURCE).unwrap();
    let at = archive
        .append(SITE, &pair("a", data.as_bytes(), b"null"))
        .unwrap();
    let raw = archive.batch(at).unwrap();
    assert!(raw.len() < 512 * 1024);
    let restored = Archive::restore(SOURCE, at, [raw]).unwrap();
    assert_eq!(
        restored.read(at).unwrap().input().logical(),
        data.as_bytes()
    );
}

#[test]
fn data_uri_prefix_is_not_part_of_the_retained_base64_payload() {
    let image = (0..35_000u32)
        .map(|i| format!("{i:08}"))
        .collect::<String>();
    let bare = format!("\"{image}\"");
    let prefixed = format!("\"data:image/png;base64,{image}\"");
    let mut archive = Archive::new(SOURCE).unwrap();
    let at = archive
        .append(SITE, &pair("a", bare.as_bytes(), prefixed.as_bytes()))
        .unwrap();
    assert!(archive.batch(at).unwrap().len() < image.len() + 4096);
    let snapshot = archive.read(at).unwrap();
    assert_eq!(snapshot.input.logical, bare.as_bytes());
    assert_eq!(snapshot.input.prepared, prefixed.as_bytes());
}
