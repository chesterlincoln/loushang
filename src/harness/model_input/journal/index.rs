//! Private control format. The trusted host must protect this file separately.
//! A checksum detects damage, not rollback or deliberate replacement.
use super::{Archive, Checkpoint, Error, Id, R, archive, files::Pair};
use sha2::{Digest, Sha256};

const MAGIC: &[u8; 8] = b"LSINPUT1";
const HEADER: usize = 8 + 32 + 4 * 16 + 32;
const RECORD: usize = 4 + 32;
const LIMIT: usize = HEADER + RECORD * archive::MAX_BATCHES;

fn header(source: Id, files: &Pair) -> R<Vec<u8>> {
    let mut buf = Vec::with_capacity(HEADER);
    buf.extend(MAGIC);
    buf.extend(source);
    for n in files.objects()?.into_iter().flatten() {
        buf.extend(n.to_le_bytes());
    }
    buf.extend(Sha256::digest(&buf));
    Ok(buf)
}
pub(super) fn initialize(source: Id, files: &mut Pair) -> R<()> {
    let encoded = header(source, files)?;
    files.establish(Some(&encoded))
}

pub(super) fn record(at: Checkpoint, len: usize) -> R<[u8; RECORD]> {
    let mut buf = [0; RECORD];
    buf[..4].copy_from_slice(
        &u32::try_from(len)
            .map_err(|_| Error::Corrupt)?
            .to_le_bytes(),
    );
    buf[4..].copy_from_slice(&at.seal);
    Ok(buf)
}

pub(super) fn load(source: Id, files: &Pair) -> R<Archive> {
    let control = files.load_control(LIMIT)?;
    let (stored, frames) = control.split_at_checked(HEADER).ok_or(Error::Corrupt)?;
    let (body, digest) = stored.split_at(HEADER - 32);
    if !body.starts_with(MAGIC) || Sha256::digest(body)[..] != *digest {
        return Err(Error::Corrupt);
    }
    if body[8..40] != source {
        return Err(Error::Diverged);
    }
    if stored != header(source, files)? || !frames.len().is_multiple_of(RECORD) {
        return Err(Error::Corrupt);
    }

    let mut points = Vec::with_capacity(frames.len() / RECORD);
    let mut size = 0usize;
    let mut tip = Archive::new(source).map_err(Error::Archive)?.checkpoint();
    for raw in frames.as_chunks::<RECORD>().0 {
        let (length, seal) = raw.split_first_chunk::<4>().ok_or(Error::Corrupt)?;
        let len = u32::from_le_bytes(*length) as usize;
        size = size.checked_add(len).ok_or(Error::Corrupt)?;
        if len == 0 || size > archive::MAX_ENCODED {
            return Err(Error::Corrupt);
        }
        tip.count += 1;
        tip.seal.copy_from_slice(seal);
        points.push((size - len..size, tip));
    }
    let bytes = files.load_data(size)?;
    if bytes.len() != size {
        return Err(Error::Corrupt);
    }
    let archive = Archive::restore(
        source,
        tip,
        points.iter().map(|(range, _)| &bytes[range.clone()]),
    )
    .map_err(|_| Error::Corrupt)?;
    for (_, at) in points {
        if archive.position(at.count) != Some(at) {
            return Err(Error::Corrupt);
        }
    }
    files.check()?;
    Ok(archive)
}
