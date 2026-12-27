use super::*;
use crate::ai::{Catalog, Context, Generation, Prepared, Request};
use std::{
    fs::{self, Permissions},
    os::unix::fs::PermissionsExt,
};
use tempfile::TempDir;

pub(super) const SOURCE: Id = [1; 32];
pub(super) struct Fixture {
    pub(super) dirs: [TempDir; 2],
    pub(super) data: File,
    pub(super) control: File,
}
impl Fixture {
    fn new() -> (Self, Journal) {
        let r = Self::empty();
        let w = Journal::create(SOURCE, &r.data, &r.control).unwrap();
        (r, w)
    }
    pub(super) fn tracked() -> (Self, Journal) {
        let r = Self::empty();
        let w = Journal::create_tracked(SOURCE, &r.data, &r.control).unwrap();
        (r, w)
    }
    fn empty() -> Self {
        let dirs = std::array::from_fn(|_| {
            tempfile::Builder::new()
                .permissions(Permissions::from_mode(0o700))
                .tempdir()
                .unwrap()
        });
        let [data, control] = dirs.each_ref().map(|d| File::open(d.path()).unwrap());
        Self {
            dirs,
            data,
            control,
        }
    }
    pub(super) fn path(&self, n: usize) -> std::path::PathBuf {
        fs::read_dir(self.dirs[n].path())
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path()
    }
    fn reject(&self, at: Checkpoint) {
        assert_eq!(
            inspect(SOURCE, at, &self.data, &self.control).unwrap_err(),
            Error::Corrupt
        );
        assert_eq!(
            Journal::resume(SOURCE, at, &self.data, &self.control).unwrap_err(),
            Error::Corrupt
        );
    }
}
pub(super) fn finish(writer: &mut Journal, start: Checkpoint) -> R<()> {
    writer.close_call(
        [3; 32],
        start,
        Ok((
            crate::ai::Outcome {
                call_id: "first",
                attempts: 1,
                result: Ok(crate::ai::Stop::Complete),
                usage: &crate::ai::Usage::default(),
            },
            &[crate::ai::Transport::Response],
        )),
    )
}

pub(super) fn attempt(id: &str) -> Projection {
    numbered(id, 1)
}

pub(super) fn numbered(id: &str, number: u16) -> Projection {
    let c = Catalog::from_json(include_str!("../../../../data/lab.json")).unwrap();
    let m = c.resolve("lab/writer").unwrap();
    Projection::capture(
        Request {
            model: m,
            context: &Context::user("hello"),
            generation: &Generation::default(),
            streaming: true,
            schema: None,
        },
        Prepared {
            call_id: id,
            attempt: number,
            model: m.id(),
            body: &serde_json::json!({"code":"hello"}),
        },
    )
    .unwrap()
}

#[test]
fn no_allocation_for_unbounded_sparse_tails() {
    for side in 0..2 {
        let (r, w) = Fixture::new();
        let at = w.confirmed();
        drop(w);
        File::options()
            .write(true)
            .open(r.path(side))
            .unwrap()
            .set_len(1 << 34)
            .unwrap();
        r.reject(at);
    }
}

#[test]
fn validate_each_control_position_even_with_complete_tip() {
    let (r, mut w) = Fixture::new();
    let header = fs::metadata(r.path(1)).unwrap().len() as usize;
    w.append([3; 32], &attempt("first")).unwrap();
    let middle = fs::metadata(r.path(1)).unwrap().len() as usize;
    let tip = w.append([4; 32], &attempt("second")).unwrap();
    drop(w);
    let original = fs::read(r.path(1)).unwrap();
    for offset in [header, header + 4, middle - 1, middle, middle + 4] {
        let mut copy = original.clone();
        copy[offset] ^= 128;
        fs::write(r.path(1), copy).unwrap();
        r.reject(tip)
    }
    let mut copy = original;
    copy[middle..middle + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    fs::write(r.path(1), copy).unwrap();
    r.reject(tip)
}

#[test]
fn loss_of_privacy_fences_before_any_new_batch() {
    for side in 0..2 {
        for root in [true, false] {
            let (r, mut w) = Fixture::new();
            let old = w.confirmed();
            let path = if root {
                r.dirs[side].path().to_path_buf()
            } else {
                r.path(side)
            };
            let before = [0, 1].map(|n| fs::read(r.path(n)).unwrap());
            fs::set_permissions(&path, Permissions::from_mode(0o740)).unwrap();
            let p = attempt("first");
            assert_eq!(w.append([3; 32], &p), Err(Error::Unconfirmed));
            fs::set_permissions(
                &path,
                Permissions::from_mode(if root { 0o700 } else { 0o600 }),
            )
            .unwrap();
            assert!(w.fenced());
            assert_eq!(w.confirmed(), old);
            assert_eq!(w.append([3; 32], &p), Err(Error::Fenced));
            assert_eq!(before, [0, 1].map(|n| fs::read(r.path(n)).unwrap()));
        }
    }
}

#[test]
fn contention_on_second_root_releases_first_and_respects_borrowed_descriptions() {
    let (r, w) = Fixture::new();
    let at = w.confirmed();
    drop(w);
    r.control.try_lock().unwrap();
    assert_eq!(
        Journal::resume(SOURCE, at, &r.data, &r.control).unwrap_err(),
        Error::Busy
    );
    File::open(r.dirs[0].path()).unwrap().try_lock().unwrap();
    assert_eq!(
        inspect(SOURCE, at, &r.data, &r.control).unwrap_err(),
        Error::Busy
    );
    r.control.unlock().unwrap();
    Journal::resume(SOURCE, at, &r.data, &r.control).unwrap();
}
