//! 只通过公共 API 准备和核实。故障场景按追加前后文件变化找到目标，不解析编码。
use loushang::{
    ai::{Catalog, Context, Generation, Prepared, Request},
    harness::model_input::{
        Projection,
        archive::{Archive, Checkpoint, Error as ArchiveError},
        journal::{Error, Journal, inspect},
    },
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    fs::{self, File, Permissions},
    os::unix::fs::{PermissionsExt, symlink},
    path::PathBuf,
};
use tempfile::TempDir;

const SOURCE: [u8; 32] = [173; 32];
const SITE: [u8; 32] = [187; 32];
const NEXT: [u8; 32] = [205; 32];
const CALL: &str = "private-call";
const TEXT: &str = "private-history 标题被截断";

fn input(call_id: &str, attempt: u16, text: &str, variant: u8) -> Projection {
    let catalog = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    Projection::capture(
        Request {
            model,
            context: &Context::user(text),
            generation: &Generation::default(),
            streaming: false,
            schema: None,
        },
        Prepared {
            model: model.id(),
            call_id,
            attempt,
            body: &json!({"private-body": variant}),
        },
    )
    .unwrap()
}

fn empty() -> Checkpoint {
    Archive::new(SOURCE).unwrap().checkpoint()
}

type Files = BTreeMap<PathBuf, Vec<u8>>;
struct Roots([TempDir; 2]);

impl Roots {
    fn new() -> Self {
        Self(std::array::from_fn(|_| {
            tempfile::Builder::new()
                .permissions(Permissions::from_mode(0o700))
                .tempdir()
                .unwrap()
        }))
    }

    fn open(&self) -> [File; 2] {
        self.0
            .each_ref()
            .map(|root| File::open(root.path()).unwrap())
    }

    fn files(&self) -> Files {
        self.0
            .iter()
            .flat_map(|root| fs::read_dir(root.path()).unwrap())
            .map(|entry| {
                let path = entry.unwrap().path();
                let bytes = fs::read(&path).unwrap();
                (path, bytes)
            })
            .collect()
    }

    fn reject_both(&self, at: Checkpoint, error: Error) {
        let before = self.files();
        let [data, control] = self.open();
        assert_eq!(inspect(SOURCE, at, &data, &control).unwrap_err(), error);
        assert_eq!(
            Journal::resume(SOURCE, at, &data, &control).unwrap_err(),
            error
        );
        assert_eq!(self.files(), before);
    }

    // 每个目录有一个文件因提交增长，同时核对旧前缀保持不变。
    fn append_paths(&self, before: &Files) -> [PathBuf; 2] {
        let after = self.files();
        for (path, bytes) in before {
            assert!(after[path].starts_with(bytes));
        }
        self.0.each_ref().map(|root| {
            let mut changed = after.iter().filter(|(path, bytes)| {
                path.starts_with(root.path()) && before.get(*path) != Some(*bytes)
            });
            let path = changed.next().unwrap().0;
            assert!(changed.next().is_none());
            assert_eq!(fs::metadata(path).unwrap().permissions().mode() & 0o077, 0);
            path.clone()
        })
    }

    fn started(&self) -> (Journal, Checkpoint, [PathBuf; 2]) {
        let [data, control] = self.open();
        let mut writer = Journal::create(SOURCE, &data, &control).unwrap();
        let before = self.files();
        let at = writer.append(SITE, &input(CALL, 1, TEXT, 1)).unwrap();
        (writer, at, self.append_paths(&before))
    }
}

#[test]
fn creation_is_exclusive_and_even_the_empty_history_can_be_verified() {
    let roots = Roots::new();
    let [data, control] = roots.open();
    roots.reject_both(empty(), Error::Missing);
    assert_eq!(
        Journal::create([0; 32], &data, &control).unwrap_err(),
        Error::Invalid
    );
    let [same, _] = roots.open();
    assert_eq!(
        Journal::create(SOURCE, &data, &same).unwrap_err(),
        Error::Invalid
    );
    assert!(roots.files().is_empty());

    let writer = Journal::create(SOURCE, &data, &control).unwrap();
    assert_eq!(writer.confirmed(), empty());
    assert!(!writer.fenced());
    let original = roots.files();
    std::thread::scope(|scope| {
        scope
            .spawn(|| roots.reject_both(empty(), Error::Busy))
            .join()
            .unwrap();
    });
    drop(writer);
    assert_eq!(
        Journal::create(SOURCE, &data, &control).unwrap_err(),
        Error::Occupied
    );
    let reader = inspect(SOURCE, empty(), &data, &control).unwrap();
    assert_eq!(reader.observed(), empty());
    assert_eq!(reader.position(0), Some(empty()));
    assert_eq!(reader.position(1), None);
    assert_eq!(
        reader.read(empty()).unwrap_err(),
        Error::Archive(ArchiveError::Position)
    );
    assert_eq!(roots.files(), original);
}

#[test]
fn each_attempt_matches_the_archive_and_only_the_exact_tip_can_resume() {
    let roots = Roots::new();
    let [data, control] = roots.open();
    let first = input(CALL, 1, TEXT, 1);
    let retry = input(CALL, 2, TEXT, 1);
    let changed = input(CALL, 3, TEXT, 2);
    let follow_up = input("follow-up", 1, "测量结果为 360px", 3);
    let attempts = [
        (SITE, &first),
        (SITE, &retry),
        (SITE, &changed),
        (NEXT, &follow_up),
    ];
    let mut reference = Archive::new(SOURCE).unwrap();
    let positions = attempts.map(|(site, projection)| reference.append(site, projection).unwrap());
    let [a, b, c, d] = positions;
    let mut writer = Journal::create(SOURCE, &data, &control).unwrap();
    assert_eq!(writer.append(SITE, &first), Ok(a));
    drop(writer);
    drop([data, control]);

    let [data, control] = roots.open();
    let mut writer = Journal::resume(SOURCE, a, &data, &control).unwrap();
    let original = roots.files();
    assert_eq!(
        writer.append([0; 32], &retry),
        Err(Error::Archive(ArchiveError::Identity))
    );
    let altered = input(CALL, 2, "更换历史", 1);
    for (site, invalid) in [
        (SITE, &first),
        (NEXT, &retry),
        (SITE, &changed),
        (SITE, &altered),
        (SITE, &follow_up),
    ] {
        assert_eq!(
            writer.append(site, invalid),
            Err(Error::Archive(ArchiveError::Sequence))
        );
        assert_eq!(writer.confirmed(), a);
        assert!(!writer.fenced());
        assert_eq!(roots.files(), original);
    }
    assert_eq!(writer.append(SITE, &retry), Ok(b));
    roots.append_paths(&original);
    assert_eq!(writer.append(SITE, &changed), Ok(c));
    assert_eq!(writer.append(NEXT, &follow_up), Ok(d));
    assert_eq!(writer.confirmed(), d);
    drop(writer);

    let before = roots.files();
    for floor in [empty(), a, c] {
        assert_eq!(
            Journal::resume(SOURCE, floor, &data, &control).unwrap_err(),
            Error::Diverged
        );
        let reader = inspect(SOURCE, floor, &data, &control).unwrap();
        assert_eq!(reader.observed(), d);
        assert_eq!(reader.position(0), Some(empty()));
        assert_eq!(reader.position(d.count + 1), None);
        assert_eq!(reader.position(u32::MAX), None);
        for (at, (site, expected)) in positions.into_iter().zip(attempts).rev() {
            assert_eq!(reader.position(at.count), Some(at));
            let snapshot = reader.read(at).unwrap();
            let actual = snapshot.input();
            assert_eq!(snapshot.site(), site);
            assert_eq!(actual.call_id(), expected.call_id());
            assert_eq!(actual.attempt(), expected.attempt());
            assert_eq!(actual.logical(), expected.logical());
            assert_eq!(actual.prepared(), expected.prepared());
            assert_eq!(actual.logical_digest(), expected.logical_digest());
            assert_eq!(actual.prepared_digest(), expected.prepared_digest());
        }
    }
    assert_eq!(roots.files(), before);
}

#[test]
fn another_source_a_fork_and_a_future_receipt_do_not_authorize_access() {
    let roots = Roots::new();
    let (writer, at, _) = roots.started();
    drop(writer);
    let [data, control] = roots.open();
    let other = Archive::new(NEXT).unwrap().checkpoint();
    assert_eq!(
        inspect(NEXT, other, &data, &control).unwrap_err(),
        Error::Diverged
    );
    assert_eq!(
        Journal::resume(NEXT, other, &data, &control).unwrap_err(),
        Error::Diverged
    );
    let mut fork = Archive::new(SOURCE).unwrap();
    let alternate = fork.append(SITE, &input(CALL, 1, TEXT, 2)).unwrap();
    let ahead = fork.append(SITE, &input(CALL, 2, TEXT, 2)).unwrap();
    for wrong in [other, alternate, ahead] {
        roots.reject_both(wrong, Error::Diverged);
        let reader = inspect(SOURCE, at, &data, &control).unwrap();
        assert_eq!(
            reader.read(wrong).unwrap_err(),
            Error::Archive(ArchiveError::Position)
        );
    }
}

#[test]
fn neither_side_can_be_lost_modified_or_extended_even_for_an_older_floor() {
    for side in 0..2 {
        for damage in 0..5 {
            let roots = Roots::new();
            let (mut writer, floor, paths) = roots.started();
            let path = &paths[side];
            let prefix_len = fs::metadata(path).unwrap().len();
            writer.append(SITE, &input(CALL, 2, TEXT, 1)).unwrap();
            drop(writer);
            let mut bytes = fs::read(path).unwrap();
            match damage {
                0 => fs::remove_file(path).unwrap(),
                1 => File::options()
                    .write(true)
                    .open(path)
                    .unwrap()
                    .set_len(prefix_len)
                    .unwrap(),
                2 => fs::write(path, &bytes[..bytes.len() - 1]).unwrap(),
                3 => {
                    bytes.push(0);
                    fs::write(path, bytes).unwrap();
                }
                _ => {
                    bytes[0] ^= 1;
                    fs::write(path, bytes).unwrap();
                }
            }
            roots.reject_both(floor, Error::Corrupt);
        }
    }
}

#[test]
fn replacing_either_original_with_identical_bytes_fences_the_writer() {
    for side in 0..2 {
        let roots = Roots::new();
        let (mut writer, at, paths) = roots.started();
        let path = &paths[side];
        // 先复制再替换，保证新旧对象身份不同，内容和权限相同。
        let copy = path.with_extension("replacement");
        fs::copy(path, &copy).unwrap();
        fs::rename(copy, path).unwrap();
        let before = roots.files();
        let retry = input(CALL, 2, TEXT, 1);
        assert!(writer.append(SITE, &retry).is_err());
        assert!(writer.fenced());
        assert_eq!(writer.confirmed(), at);
        assert_eq!(writer.append(SITE, &retry), Err(Error::Fenced));
        drop(writer);
        assert_eq!(roots.files(), before);
        roots.reject_both(at, Error::Corrupt);
    }
}

#[test]
fn private_roots_and_both_files_must_remain_private_and_unlinked() {
    for side in 0..2 {
        let roots = Roots::new();
        let [data, control] = roots.open();
        let root = roots.0[side].path();
        fs::set_permissions(root, Permissions::from_mode(0o750)).unwrap();
        assert_eq!(
            Journal::create(SOURCE, &data, &control).unwrap_err(),
            Error::Denied
        );
        assert!(roots.files().is_empty());
        fs::set_permissions(root, Permissions::from_mode(0o700)).unwrap();
        let (writer, at, paths) = roots.started();
        drop(writer);
        let path = &paths[side];
        fs::set_permissions(path, Permissions::from_mode(0o640)).unwrap();
        roots.reject_both(at, Error::Denied);
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o640
        );
        fs::set_permissions(path, Permissions::from_mode(0o600)).unwrap();

        let alias = root.join("alias");
        fs::hard_link(path, &alias).unwrap();
        roots.reject_both(at, Error::Denied);
        fs::remove_file(&alias).unwrap();
        fs::rename(path, &alias).unwrap();
        symlink(&alias, path).unwrap();
        roots.reject_both(at, Error::Denied);
    }
}

#[test]
fn diagnostics_keep_the_original_paths_and_the_input_private() {
    fn check_error<E: std::error::Error + Copy + Eq>() {}
    check_error::<Error>();
    let roots = Roots::new();
    let [data, control] = roots.open();
    let projection = input(CALL, 1, TEXT, 1);
    let mut writer = Journal::create(SOURCE, &data, &control).unwrap();
    let at = writer.append(SITE, &projection).unwrap();
    let error = writer.append(SITE, &projection).unwrap_err();
    let diagnostic = format!("{writer:?} {error:?} {error}");
    drop(writer);
    let reader = inspect(SOURCE, at, &data, &control).unwrap();
    let diagnostic = format!("{diagnostic} {reader:?}");
    for root in &roots.0 {
        assert!(!diagnostic.contains(root.path().file_name().unwrap().to_str().unwrap()));
    }
    for marker in [CALL, "private-history", "private-body"] {
        assert!(!diagnostic.contains(marker));
    }
    for bytes in [
        SOURCE,
        SITE,
        at.seal,
        projection.logical_digest(),
        projection.prepared_digest(),
    ] {
        let hex = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert!(!diagnostic.to_ascii_lowercase().contains(&hex));
        assert!(!diagnostic.contains(&format!("{bytes:?}")));
    }
}
