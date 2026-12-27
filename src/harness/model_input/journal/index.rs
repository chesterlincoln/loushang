//! Private control format. The trusted host must protect this file separately.
//! A checksum detects damage, not rollback or deliberate replacement.
use super::{Archive, Checkpoint, Error, Id, R, archive, files::Pair};
use sha2::{Digest, Sha256};

const LEGACY: &[u8; 8] = b"LSINPUT1";
const TRACKED: &[u8; 8] = b"LSINPUT2";
pub(super) const HEADER: usize = 8 + 32 + 4 * 16 + 32;
const RECORD: usize = 4 + 32;
// Tag + payload length + preparation seal + full revision seal.
pub(super) const TRACKED_WIDTH: usize = 1 + 4 + 32 + 32;
const MAX_CONTROL: usize = HEADER + 2 * archive::MAX_BATCHES * TRACKED_WIDTH;
const LIMIT: usize = HEADER + RECORD * archive::MAX_BATCHES;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Format {
    Preparations,
    Tracked,
}

impl Format {
    fn magic(self) -> &'static [u8; 8] {
        match self {
            Self::Preparations => LEGACY,
            Self::Tracked => TRACKED,
        }
    }
}

fn version(stored: &[u8]) -> R<Format> {
    let (body, digest) = stored.split_at(HEADER - 32);
    if Sha256::digest(body)[..] != *digest {
        return Err(Error::Corrupt);
    }
    match body.first_chunk::<8>() {
        Some(magic) if magic == LEGACY => Ok(Format::Preparations),
        Some(magic) if magic == TRACKED => Ok(Format::Tracked),
        _ => Err(Error::Corrupt),
    }
}

fn header(magic: &[u8; 8], source: Id, files: &Pair) -> R<Vec<u8>> {
    let mut buf = Vec::with_capacity(HEADER);
    buf.extend(magic);
    buf.extend(source);
    for n in files.objects()?.into_iter().flatten() {
        buf.extend(n.to_le_bytes());
    }
    buf.extend(Sha256::digest(&buf));
    Ok(buf)
}
pub(super) fn initialize(source: Id, files: &mut Pair) -> R<()> {
    let encoded = header(Format::Preparations.magic(), source, files)?;
    files.establish(Some(&encoded))
}

pub(super) fn tracked_header(source: Id, files: &Pair) -> R<Vec<u8>> {
    header(Format::Tracked.magic(), source, files)
}

pub(super) fn commit(files: &mut Pair, at: Checkpoint, batch: &[u8]) -> R<()> {
    let len = batch.len();
    let mut buf = [0; RECORD];
    buf[..4].copy_from_slice(
        &u32::try_from(len)
            .map_err(|_| Error::Corrupt)?
            .to_le_bytes(),
    );
    buf[4..].copy_from_slice(&at.seal);
    files.commit(batch, &buf)
}

// Both open paths must recognize either valid version, including a full v2 log.
pub(super) fn control(source: Id, files: &Pair, expected: Format) -> R<Vec<u8>> {
    let control = files.load_control(MAX_CONTROL)?;
    let stored = control.get(..HEADER).ok_or(Error::Corrupt)?;
    if version(stored)? != expected {
        return Err(Error::Mode);
    }
    if stored[8..40] != source {
        return Err(Error::Diverged);
    }
    if stored != header(expected.magic(), source, files)? {
        return Err(Error::Corrupt);
    }
    Ok(control)
}

pub(super) fn load(source: Id, files: &Pair) -> R<Archive> {
    let control = control(source, files, Format::Preparations)?;
    let Plan { points, size, tip } = plan(source, &control)?;
    let bytes = files.load_data(size)?;
    let archive = Archive::restore(
        source,
        tip,
        points.iter().map(|(range, _)| &bytes[range.clone()]),
    )
    .map_err(|_| Error::Corrupt)?;
    check_positions(&archive, points)?;
    files.check()?;
    Ok(archive)
}

type Points = Vec<(std::ops::Range<usize>, Checkpoint)>;
struct Plan {
    points: Points,
    size: usize,
    tip: Checkpoint,
}

fn plan(source: Id, control: &[u8]) -> R<Plan> {
    let frames = &control[HEADER..];
    if control.len() > LIMIT || !frames.len().is_multiple_of(RECORD) {
        return Err(Error::Corrupt);
    }
    let origin = Archive::new(source).map_err(Error::Archive)?.checkpoint();
    positions(origin, frames)
}

fn positions(origin: Checkpoint, frames: &[u8]) -> R<Plan> {
    let mut points = Vec::with_capacity(frames.len() / RECORD);
    let mut size = 0usize;
    let mut tip = origin;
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
    Ok(Plan { points, size, tip })
}

fn check_positions(archive: &Archive, points: Points) -> R<()> {
    for (_, at) in points {
        if archive.position(at.count) != Some(at) {
            return Err(Error::Corrupt);
        }
    }
    Ok(())
}
