//! Verify every full revision before decoding records. Restore the original
//! archive once, then compare each terminal with the actual preceding group.
use super::{
    Archive, Error, Group, History, Id, Pair, R, Readback, Record, Revision, Terminal,
    frames::{Budget, Frame, Kind, WIDTH},
    index,
};
use std::collections::HashMap;

pub(super) fn load(source: Id, files: &Pair, floor: Revision) -> R<History> {
    let control = index::control(source, files, index::Format::Tracked)?;
    let (header, body) = control.split_at(index::HEADER);
    let (frames, limit) = plan(body)?;
    let bytes = files.load_data(limit)?;
    let empty = Archive::new(source).map_err(Error::Archive)?.checkpoint();
    let origin = Revision::origin(header, empty);
    let (tip, entries) = verify(origin, floor, frames, &bytes)?;
    let history = restore(source, tip, entries)?;
    files.check()?;
    Ok(history)
}

fn restore(source: Id, tip: Revision, entries: Vec<Entry<'_>>) -> R<History> {
    let batches = entries
        .iter()
        .filter(|e| e.kind == Kind::Input)
        .map(|e| e.payload);
    let archive = Archive::restore(source, tip.prepared, batches).map_err(|_| Error::Corrupt)?;
    let outcomes = link(&archive, entries)?;
    Ok(History {
        read: Readback(archive),
        tip,
        outcomes,
    })
}

fn plan(body: &[u8]) -> R<(Vec<Frame<'_>>, usize)> {
    let (raw, tail) = body.as_chunks::<WIDTH>();
    if !tail.is_empty() {
        return Err(Error::Corrupt);
    }
    let mut budget = Budget::default();
    let mut frames = Vec::with_capacity(raw.len());
    for bytes in raw {
        let frame = Frame::parse(bytes)?;
        budget.accept(&frame)?;
        frames.push(frame);
    }
    Ok((frames, budget.size()))
}

struct Entry<'a> {
    kind: Kind,
    rev: Revision,
    payload: &'a [u8],
}

fn verify<'a>(
    mut tip: Revision,
    floor: Revision,
    frames: Vec<Frame<'_>>,
    mut bytes: &'a [u8],
) -> R<(Revision, Vec<Entry<'a>>)> {
    let mut entries = Vec::with_capacity(frames.len());
    let mut known = tip == floor;
    for frame in frames {
        let (kind, rev, payload) = frame.consume(tip, &mut bytes)?;
        entries.push(Entry { kind, rev, payload });
        known |= rev == floor;
        tip = rev;
    }
    if !known {
        return Err(Error::Diverged);
    }
    Ok((tip, entries))
}

fn link(archive: &Archive, entries: Vec<Entry<'_>>) -> R<HashMap<Id, Terminal>> {
    let mut outcomes = HashMap::new();
    for entry in entries {
        let at = entry.rev.prepared;
        let (site, _, _) = archive.identity(at).map_err(|_| Error::Corrupt)?;
        // A sealed call cannot grow, even if a forged later retry would be
        // a valid next batch under the preparation-only protocol.
        if outcomes.contains_key(&site) {
            return Err(Error::Corrupt);
        }
        if entry.kind == Kind::Terminal {
            let group = Group::ending_at(archive, at).map_err(|_| Error::Corrupt)?;
            let record = Record::decode(entry.payload)?;
            if !record.matches(site, &group.positions, group.call) {
                return Err(Error::Corrupt);
            }
            outcomes.insert(site, record.finish(entry.rev));
        }
    }
    Ok(outcomes)
}
