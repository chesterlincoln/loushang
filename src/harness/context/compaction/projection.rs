//! Render only the validated branch prefix. Never serialize an approval object.
use super::Job;
use crate::harness::{Action, Entry, Error, ResumeSelection, inputs};
use std::io::{Cursor, Write};

const LIMIT: usize = 1024 * 1024;

pub(super) fn render(job: &Job, source: &ResumeSelection<'_>) -> Result<String, Error> {
    let queue = job.sources(source, true)?;
    let mut accepted = queue.iter().flat_map(|q| q.committed());
    let n = usize::try_from(job.through).map_err(|_| Error::Invalid)?;
    let selected = source.snapshot().since(0)?.get(..n).ok_or(Error::Invalid)?;
    if !matches!(
        selected.last().map(|e| &e.action),
        Some(Action::Finish { success: true, .. })
    ) {
        return Err(Error::State);
    }
    let mut data = vec![0; LIMIT];
    let mut out = Cursor::new(&mut data[..]);
    for entry in selected {
        write_entry(&mut out, entry, selected, &mut accepted)?;
    }
    let len = out.position() as usize;
    data.truncate(len);
    String::from_utf8(data).map_err(|_| Error::Corrupt)
}

fn write_entry<'a>(
    out: &mut impl Write,
    entry: &Entry,
    selected: &[Entry],
    accepted: &mut impl Iterator<Item = (u64, &'a inputs::Record)>,
) -> Result<(), Error> {
    use Action::*;
    match &entry.action {
        Begin { prompt } => line(out, ("user", prompt)),
        Assistant { text, calls } => line(out, ("assistant", text, calls)),
        Observe {
            call,
            content,
            failed,
        }
        | Result {
            call,
            content,
            failed,
        } => line(out, ("tool", call, content, failed)),
        Input(_) => {
            consumed(entry.sequence, accepted.next()).and_then(|text| line(out, ("user", text)))
        }
        Decide {
            proposal,
            approve: false,
            ..
        } => {
            let call = declined(selected, *proposal)?;
            line(out, ("declined", call))
        }
        Propose { .. }
        | Decide { approve: true, .. }
        | Rename { .. }
        | Finish { success: true, .. } => Ok(()),
        _ => Err(Error::State),
    }
}

fn line(out: &mut impl Write, fields: impl serde::Serialize) -> Result<(), Error> {
    serde_json::to_writer(&mut *out, &fields).map_err(|_| Error::Capacity)?;
    out.write_all(b"\n").map_err(|_| Error::Capacity)
}

// The queue view provides main-history order, not submission order.
fn consumed(sequence: u64, next: Option<(u64, &inputs::Record)>) -> Result<&str, Error> {
    let (_, record) = next.filter(|(n, _)| *n == sequence).ok_or(Error::Stale)?;
    match &record.request.change {
        inputs::Change::Submit { text, .. } => Ok(text),
        _ => Err(Error::Stale),
    }
}

fn declined(selected: &[Entry], proposal: u64) -> Result<&str, Error> {
    let index = proposal
        .checked_sub(1)
        .and_then(|n| usize::try_from(n).ok())
        .ok_or(Error::Corrupt)?;
    match selected.get(index).map(|e| &e.action) {
        Some(Action::Propose { call, .. }) => Ok(call),
        _ => Err(Error::Corrupt),
    }
}
