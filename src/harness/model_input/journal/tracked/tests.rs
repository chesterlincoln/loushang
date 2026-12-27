use super::super::tests::{Fixture, SOURCE, attempt, finish, numbered};
use super::*;
use crate::ai::{Outcome, Stop, Transport, Usage};
use frames::Kind;
use std::fs;

const SITE: Id = [3; 32];

fn prepared() -> (Fixture, Journal, Revision) {
    let (f, mut w) = Fixture::tracked();
    let empty = w.revision().unwrap();
    w.append_input(SITE, &attempt("first")).unwrap();
    (f, w, empty)
}

fn reject(f: &Fixture, floor: Revision) {
    assert_eq!(
        inspect_tracked(SOURCE, floor, &f.data, &f.control).err(),
        Some(Error::Corrupt)
    );
    assert_eq!(
        Journal::resume_tracked(SOURCE, floor, &f.data, &f.control).err(),
        Some(Error::Corrupt)
    );
}

#[test]
fn no_complete_header_means_no_recovery_or_recreation() {
    let (f, w) = Fixture::tracked();
    let floor = w.revision().unwrap();
    drop(w);
    let path = f.path(1);
    let header = fs::read(&path).unwrap();
    for length in [0, 1, header.len() - 1] {
        fs::write(&path, &header[..length]).unwrap();
        reject(&f, floor);
        assert_eq!(
            Journal::create_tracked(SOURCE, &f.data, &f.control).unwrap_err(),
            Error::Occupied
        );
    }
}

#[test]
fn same_preparation_different_revision_after_sealing() {
    let (f, mut w, empty) = prepared();
    let prior = w.revision().unwrap();
    finish(&mut w, empty.prepared).unwrap();
    let tip = w.revision().unwrap();
    assert!(prior.prepared == tip.prepared);
    assert_ne!(prior.seal, tip.seal);
    drop(w);
    let visible = inspect_tracked(SOURCE, prior, &f.data, &f.control).unwrap();
    assert!(visible.observed() == tip);
    assert_eq!(
        Journal::resume_tracked(SOURCE, prior, &f.data, &f.control).unwrap_err(),
        Error::Diverged
    );
    let mut resumed = Journal::resume_tracked(SOURCE, tip, &f.data, &f.control).unwrap();
    assert_eq!(
        resumed.append_input(SITE, &numbered("first", 2)).err(),
        Some(Error::Conflict)
    );
    assert!(resumed.revision() == Some(tip));
}

#[test]
fn an_unsealed_call_stays_unknown_across_resume_and_a_new_call() {
    let (f, mut w, empty) = prepared();
    let first = w.revision().unwrap();
    assert_eq!(
        w.close_call(SITE, empty.prepared, Err(Error::MissingReport)),
        Err(Error::MissingReport)
    );
    assert_eq!(
        w.append_input([4; 32], &attempt("second")).err(),
        Some(Error::Fenced)
    );
    drop(w);
    let mut resumed = Journal::resume_tracked(SOURCE, first, &f.data, &f.control).unwrap();
    assert!(resumed.seen(SITE));
    assert!(resumed.append_input(SITE, &numbered("first", 2)).is_err());
    let at = resumed.append_input([4; 32], &attempt("second")).unwrap();
    let notice = Outcome {
        call_id: "second",
        attempts: 1,
        result: Ok(Stop::Length),
        usage: &Usage::default(),
    };
    resumed
        .close_call(
            [4; 32],
            first.prepared,
            Ok((notice, &[Transport::Response])),
        )
        .unwrap();
    drop(resumed);
    let history = inspect_tracked(SOURCE, first, &f.data, &f.control).unwrap();
    assert!(history.outcome(first.prepared).unwrap().is_none());
    assert_eq!(
        history.outcome(at).unwrap().unwrap().outcome().result,
        Ok(Stop::Length)
    );
}

#[test]
fn another_start_position_cannot_seal_a_prepared_call() {
    let (f, mut w, mut empty) = prepared();
    let before = w.revision();
    empty.prepared.seal[0] ^= 1;
    assert_eq!(finish(&mut w, empty.prepared), Err(Error::Conflict));
    assert_eq!(w.closure_error(), Some(Error::Conflict));
    assert!(w.fenced() && w.revision() == before);
    drop(w);
    let tip = before.unwrap();
    assert!(
        inspect_tracked(SOURCE, tip, &f.data, &f.control)
            .unwrap()
            .outcome(tip.prepared)
            .unwrap()
            .is_none()
    );
}

#[test]
fn every_control_and_data_frame_is_checked_even_with_an_empty_floor() {
    let (f, mut w, empty) = prepared();
    let boundary = fs::metadata(f.path(0)).unwrap().len() as usize;
    finish(&mut w, empty.prepared).unwrap();
    drop(w);
    for (side, offsets) in [
        (0, vec![0, boundary - 1, boundary]),
        (
            1,
            vec![
                0,
                index::HEADER,
                index::HEADER + 1,
                index::HEADER + 5,
                index::HEADER + frames::WIDTH - 1,
                index::HEADER + frames::WIDTH,
            ],
        ),
    ] {
        let path = f.path(side);
        let bytes = fs::read(&path).unwrap();
        for offset in offsets.into_iter().chain([bytes.len() - 1]) {
            let mut altered = bytes.clone();
            altered[offset] ^= 128;
            fs::write(&path, &altered).unwrap();
            reject(&f, empty);
        }
        fs::write(&path, &bytes[..bytes.len() - 1]).unwrap();
        reject(&f, empty);
        fs::write(&path, &bytes).unwrap();
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(1 << 34)
            .unwrap();
        reject(&f, empty);
        fs::write(&path, bytes).unwrap();
    }
    assert!(inspect_tracked(SOURCE, empty, &f.data, &f.control).is_ok());
}

// Use the real frame writer to test structural validation independently of
// checksums. Only these private tests can create a terminal outside the gate.
fn result(site: Id, position: Checkpoint, id: &str) -> Vec<u8> {
    let out = Outcome {
        call_id: id,
        attempts: 1,
        result: Ok(Stop::Complete),
        usage: &Usage::default(),
    };
    Record::new(site, vec![position], out, &[Transport::Response])
        .unwrap()
        .encode()
        .unwrap()
}

fn inject(w: &mut Journal, kind: Kind, at: Checkpoint, bytes: &[u8]) {
    let tip = w.revision().unwrap();
    frames::commit(&mut w.files, tip, kind, at, bytes).unwrap();
}

#[test]
fn valid_frame_seals_cannot_bind_another_site_call_or_preparation() {
    for (site, id, alter) in [
        ([4; 32], "first", false),
        (SITE, "other", false),
        (SITE, "first", true),
    ] {
        let (f, mut w, empty) = prepared();
        let at = w.confirmed();
        let mut position = at;
        if alter {
            position.seal[0] ^= 1;
        }
        inject(&mut w, Kind::Terminal, at, &result(site, position, id));
        drop(w);
        reject(&f, empty);
    }
}

#[test]
fn no_terminal_can_omit_an_actual_preparation() {
    let (f, mut w, empty) = prepared();
    let at = w.append_input(SITE, &numbered("first", 2)).unwrap();
    inject(&mut w, Kind::Terminal, at, &result(SITE, at, "first"));
    drop(w);
    reject(&f, empty);
}

#[test]
fn reject_extensions_and_duplicate_terminals_even_with_valid_seals() {
    for duplicate in [true, false] {
        let (f, mut w, empty) = prepared();
        finish(&mut w, empty.prepared).unwrap();
        if duplicate {
            let at = w.confirmed();
            inject(&mut w, Kind::Terminal, at, &result(SITE, at, "first"));
        } else {
            let next = w.history.append(SITE, &numbered("first", 2)).unwrap();
            let batch = w.history.batch(next).unwrap().to_vec();
            inject(&mut w, Kind::Input, next, &batch);
        }
        drop(w);
        reject(&f, empty);
    }
}

#[test]
fn reject_incomplete_or_oversized_control_before_allocating_data() {
    use crate::harness::model_input::{archive, journal::terminal};
    fn raw(kind: Kind, len: usize) -> [u8; frames::WIDTH] {
        let mut control = [0; frames::WIDTH];
        control[0] = kind as u8;
        control[1..5].copy_from_slice(&(len as u32).to_le_bytes());
        control
    }
    let mut budget = frames::Budget::default();
    let prep = raw(Kind::Input, archive::MAX_ENCODED / archive::MAX_BATCHES);
    let term = raw(Kind::Terminal, terminal::LIMIT);
    for _ in 0..archive::MAX_BATCHES {
        budget
            .accept(&frames::Frame::parse(&prep).unwrap())
            .unwrap();
        budget
            .accept(&frames::Frame::parse(&term).unwrap())
            .unwrap();
    }
    assert_eq!(
        budget.size(),
        archive::MAX_ENCODED + archive::MAX_BATCHES * terminal::LIMIT
    );
    assert_eq!(
        budget.accept(&frames::Frame::parse(&prep).unwrap()),
        Err(Error::Corrupt)
    );
    let mut distinct = frames::Budget::default();
    let full = raw(Kind::Input, archive::MAX_ENCODED);
    distinct
        .accept(&frames::Frame::parse(&full).unwrap())
        .unwrap();
    let overflow = raw(Kind::Terminal, terminal::LIMIT + 1);
    assert_eq!(
        distinct.accept(&frames::Frame::parse(&overflow).unwrap()),
        Err(Error::Corrupt)
    );
    assert_eq!(
        distinct.accept(&frames::Frame::parse(&prep).unwrap()),
        Err(Error::Corrupt)
    );
    assert_eq!(
        frames::Frame::parse(&raw(Kind::Input, 0)).err(),
        Some(Error::Corrupt)
    );
}

#[test]
fn a_valid_revision_from_another_pair_is_not_a_trusted_floor() {
    let (_first, w) = Fixture::tracked();
    let wrong = w.revision().unwrap();
    let (f, other) = Fixture::tracked();
    let right = other.revision().unwrap();
    assert!(wrong.prepared == right.prepared);
    assert_ne!(wrong.seal, right.seal);
    drop(other);
    assert_eq!(
        inspect_tracked(SOURCE, wrong, &f.data, &f.control).err(),
        Some(Error::Diverged)
    );
    assert_eq!(
        Journal::resume_tracked(SOURCE, wrong, &f.data, &f.control).err(),
        Some(Error::Diverged)
    );
}
