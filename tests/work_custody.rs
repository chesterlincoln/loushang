#![cfg(target_os = "linux")]
use loushang::harnesswork::{
    custody::{Ack, Error as E, Journal, Key, Status, load},
    rebuild::{Mark, Readback},
    *,
};
use std::{
    fs::{self, File},
    os::unix::fs::{PermissionsExt, symlink},
    path::PathBuf,
};
fn location() -> (tempfile::TempDir, File) {
    let t = tempfile::tempdir().unwrap();
    fs::set_permissions(t.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let fd = File::open(t.path()).unwrap();
    (t, fd)
}
struct Storage {
    a: tempfile::TempDir,
    b: tempfile::TempDir,
    data: File,
    index: File,
}
impl Storage {
    fn new() -> Self {
        let (a, data) = location();
        let (b, index) = location();
        Self { a, b, data, index }
    }
    fn open(&self, k: &Key, min: Option<&Mark>) -> Result<Readback, E> {
        load(k, min, &self.data, &self.index)
    }
    fn reserve(&self, b: &mut Ledger, k: &Key) -> Result<Journal, E> {
        Journal::reserve(b, k, &self.data, &self.index)
    }
    fn files(&self) -> [PathBuf; 2] {
        [&self.a, &self.b].map(|d| {
            let mut entries = fs::read_dir(d.path()).unwrap();
            let p = entries.next().unwrap().unwrap().path();
            assert!(entries.next().is_none());
            p
        })
    }
    fn bytes(&self) -> [Vec<u8>; 2] {
        self.files().map(|p| fs::read(p).unwrap())
    }
}
fn original() -> (Ledger, Key) {
    let work = WorkId {
        scope: Scope {
            product: "office".into(),
            workspace: "city".into(),
        },
        id: "item".into(),
    };
    let book = Ledger::new(work.scope.clone()).unwrap();
    let key = Key {
        ledger: book.archive_id(),
        work,
    };
    (book, key)
}
fn accept(b: &mut Ledger, key: &Key) -> Receipt {
    b.accept(Admission {
        operation: "admit".into(),
        work: key.work.clone(),
        target: "plan".into(),
        revision: 4,
        batch: "spring".into(),
        method: "stock".into(),
        method_revision: 3,
        binding: "spec".into(),
        steps: ["count", "review"]
            .map(|t| Step {
                id: t.into(),
                role: t.into(),
            })
            .to_vec(),
        origins: vec![origin()],
    })
    .unwrap()
}
fn origin() -> Origin {
    Origin {
        store: "source".into(),
        session: "s1".into(),
        branch: "main".into(),
    }
}
fn add(b: &mut Ledger, h: &Receipt, position: u64) -> Receipt {
    b.link(
        h,
        Link {
            operation: format!("link-{position}"),
            step: "count".into(),
            source: Source {
                work: h.work().clone(),
                origin: origin(),
                position,
                version: "v1".into(),
            },
        },
    )
    .unwrap()
}
fn store(j: &mut Journal, b: &Ledger, h: &Receipt) -> Mark {
    let Ack::Stored(m) = j.append(b, h).unwrap() else {
        panic!()
    };
    assert_eq!(j.status(), Status::Confirmed(m.clone()));
    assert_eq!(m, b.capture(h).unwrap().mark);
    m
}
#[test]
fn serial_confirmation_reuses_one_history_and_separate_index() {
    let dir = Storage::new();
    let (mut b, k) = original();
    assert_eq!(dir.open(&k, None).err(), Some(E::Missing));
    let mut j = dir.reserve(&mut b, &k).unwrap();
    assert_eq!(j.status(), Status::Ready);
    let first = accept(&mut b, &k);
    let mut previous = store(&mut j, &b, &first);
    let floor = previous.clone();
    let mut h = first.clone();
    for n in 1..=30 {
        h = add(&mut b, &h, n);
        assert_eq!(j.append(&b, &first), Err(E::Stale));
        assert_eq!(j.status(), Status::Confirmed(previous));
        previous = store(&mut j, &b, &h);
        let before = dir.bytes();
        assert_eq!(j.append(&b, &h), Ok(Ack::Known(previous.clone())));
        assert_eq!(dir.bytes(), before);
        assert_eq!(before[0], b.capture(&h).unwrap().bytes);
    }
    assert_eq!(dir.open(&k, None).err(), Some(E::Busy));
    drop(j);
    let before = dir.bytes();
    let view = dir.open(&k, Some(&floor)).unwrap();
    assert_eq!(view.mark(), &previous);
    assert_eq!(view.find("link-30").unwrap().sequence(), 30);
    assert_eq!(view.history().len(), 31);
    assert!(view.find("absent").is_none());
    assert_eq!(dir.bytes(), before);
    assert_eq!(dir.reserve(&mut b, &k).err(), Some(E::Occupied));
    let mut wrong = floor;
    wrong.digest[0] ^= 1;
    assert_eq!(dir.open(&k, Some(&wrong)).err(), Some(E::Conflict));
    wrong.sequence = 31;
    assert_eq!(dir.open(&k, Some(&wrong)).err(), Some(E::Behind));
    let (_, other) = original();
    assert_eq!(dir.open(&other, None).err(), Some(E::Foreign));
}
#[test]
fn preflight_competition_empty_and_single_owner() {
    let d = Storage::new();
    let second = Storage::new();
    let (mut b, k) = original();
    let (mut other, key) = original();
    assert_eq!(d.reserve(&mut b, &key).err(), Some(E::Foreign));
    assert_eq!(
        Journal::reserve(&mut b, &k, &d.data, &d.data).err(),
        Some(E::Invalid)
    );
    let j = d.reserve(&mut b, &k).unwrap();
    assert_eq!(d.reserve(&mut other, &key).err(), Some(E::Busy));
    assert_eq!(
        Journal::reserve(&mut other, &key, &second.data, &d.index).err(),
        Some(E::Busy)
    );
    assert_eq!(second.reserve(&mut b, &k).err(), Some(E::Occupied));
    drop(j);
    assert_eq!(d.open(&k, None).err(), Some(E::Empty));
    assert_eq!(d.reserve(&mut other, &key).err(), Some(E::Occupied));
    assert_eq!(second.reserve(&mut b, &k).err(), Some(E::Occupied));
    accept(&mut other, &key);
    assert_eq!(second.reserve(&mut other, &key).err(), Some(E::Occupied));
}
#[test]
fn foreign_receipt_wrong_ledger_and_skipped_position_cannot_publish() {
    let d = Storage::new();
    let (mut b, k) = original();
    let (mut other, key) = original();
    let mut j = d.reserve(&mut b, &k).unwrap();
    let h = accept(&mut b, &k);
    let foreign = accept(&mut other, &key);
    assert_eq!(j.append(&other, &foreign), Err(E::Foreign));
    assert_eq!(j.append(&b, &foreign), Err(E::Foreign));
    let mark = store(&mut j, &b, &h);
    let a = add(&mut b, &h, 1);
    let c = add(&mut b, &a, 2);
    assert_eq!(j.append(&b, &c), Err(E::Gap));
    assert_eq!(j.append(&b, &a), Err(E::Stale));
    assert_eq!(j.status(), Status::Confirmed(mark));
    drop(j);
    assert_eq!(d.open(&k, None).unwrap().history().len(), 1);
}
#[test]
fn one_sided_truncation_tampering_replacement_and_known_rollback() {
    let d = Storage::new();
    let (mut b, k) = original();
    let mut j = d.reserve(&mut b, &k).unwrap();
    let h = accept(&mut b, &k);
    let floor = store(&mut j, &b, &h);
    let old = d.bytes();
    let next = add(&mut b, &h, 1);
    let mark = store(&mut j, &b, &next);
    drop(j);
    let current = d.bytes();
    let paths = d.files();
    for i in 0..=1 {
        let p = &paths[i];
        fs::write(p, &current[i][..current[i].len() - 1]).unwrap();
        assert_eq!(d.open(&k, None).err(), Some(E::Incomplete));
        let mut changed = current[i].clone();
        *changed.last_mut().unwrap() ^= 1;
        fs::write(p, &changed).unwrap();
        assert_eq!(d.open(&k, None).err(), Some(E::Corrupt));
        fs::write(p, &current[i]).unwrap();
        let saved = p.with_extension("saved");
        fs::rename(p, &saved).unwrap();
        assert_eq!(d.open(&k, None).err(), Some(E::Incomplete));
        fs::write(p, &current[i]).unwrap();
        fs::set_permissions(p, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(d.open(&k, None).err(), Some(E::Foreign));
        fs::remove_file(p).unwrap();
        fs::rename(saved, p).unwrap();
    }
    assert_eq!(
        load(&k, None, &d.index, &d.data).err(),
        Some(E::Unsupported)
    );
    for i in 0..=1 {
        fs::write(&paths[i], &old[i]).unwrap();
    }
    assert_eq!(d.open(&k, Some(&mark)).err(), Some(E::Behind));
    assert_eq!(d.open(&k, None).unwrap().mark(), &floor);
}
#[test]
fn unsafe_objects_and_loss_of_active_binding_fail_closed() {
    let d = Storage::new();
    let (mut b, k) = original();
    fs::set_permissions(d.a.path(), fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(d.reserve(&mut b, &k).err(), Some(E::Denied));
    fs::set_permissions(d.a.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let mut j = d.reserve(&mut b, &k).unwrap();
    let h = accept(&mut b, &k);
    let mark = store(&mut j, &b, &h);
    let p = &d.files()[0];
    let backup = p.with_extension("moved");
    fs::rename(p, &backup).unwrap();
    symlink(&backup, p).unwrap();
    let l = add(&mut b, &h, 1);
    assert_eq!(j.append(&b, &l), Err(E::Unconfirmed));
    assert_eq!(j.status(), Status::Uncertain(Some(mark.clone())));
    drop(j);
    assert_eq!(d.open(&k, None).err(), Some(E::Denied));
    fs::remove_file(p).unwrap();
    fs::hard_link(&backup, p).unwrap();
    assert_eq!(d.open(&k, None).err(), Some(E::Denied));
    fs::remove_file(&backup).unwrap();
    assert_eq!(d.open(&k, None).unwrap().mark(), &mark);
}

#[test]
fn process_exit_releases_only_the_storage_locks() {
    use std::{
        env,
        io::{Read, Write},
        process::{Command, Stdio},
        thread,
        time::{Duration, Instant},
    };
    const ROLE: &str = "HW05_TEST_CHILD_PROCESS";
    if env::var(ROLE).as_deref() == Ok("worker") {
        let data = File::open("data").unwrap();
        let control = File::open("control").unwrap();
        let (mut book, key) = original();
        File::create_new("identity")
            .unwrap()
            .write_all(&key.ledger)
            .unwrap();
        let mut j = Journal::reserve(&mut book, &key, &data, &control).unwrap();
        let first = accept(&mut book, &key);
        store(&mut j, &book, &first);
        let h = add(&mut book, &first, 1);
        store(&mut j, &book, &h);
        File::create_new("ready").unwrap();
        let mut one = [0u8; 1];
        let _ = std::io::stdin().read(&mut one);
        drop(j);
        return;
    }
    let (private, _) = location();
    let root = private.path();
    for name in ["data", "control"] {
        fs::create_dir(root.join(name)).unwrap();
        fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o700)).unwrap();
    }
    let data = File::open(root.join("data")).unwrap();
    let control = File::open(root.join("control")).unwrap();
    let mut child = Command::new(env::current_exe().unwrap())
        .args(["--exact", "process_exit_releases_only_the_storage_locks"])
        .env(ROLE, "worker")
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let until = Instant::now() + Duration::from_secs(15);
    while !root.join("ready").exists()
        && Instant::now() < until
        && child.try_wait().unwrap().is_none()
    {
        thread::sleep(Duration::from_millis(10));
    }
    let (mut other, second) = original();
    let writing = Journal::reserve(&mut other, &second, &data, &control).err();
    let observing = load(&second, None, &data, &control).err();
    if child.try_wait().unwrap().is_none() {
        child.kill().unwrap();
    }
    let status = child.wait().unwrap();
    assert!(root.join("ready").exists());
    assert!(!status.success());
    assert_eq!(writing, Some(E::Busy));
    assert_eq!(observing, Some(E::Busy));
    assert_eq!(
        Journal::reserve(&mut other, &second, &data, &control).err(),
        Some(E::Occupied)
    );
    let key = Key {
        ledger: fs::read(root.join("identity")).unwrap().try_into().unwrap(),
        work: second.work,
    };
    let b = load(&key, None, &data, &control).unwrap();
    assert_eq!(b.history().len(), 2);
    assert_eq!(b.find("link-1").unwrap().sequence(), 1);
    assert_eq!(
        other.capture(b.find("admit").unwrap()),
        Err(rebuild::Fault::Foreign)
    );
}

#[test]
fn removing_one_file_during_first_append_cannot_be_retried() {
    let d = Storage::new();
    let (mut b, k) = original();
    let mut j = d.reserve(&mut b, &k).unwrap();
    let a = accept(&mut b, &k);
    fs::remove_file(&d.files()[1]).unwrap();
    assert_eq!(j.append(&b, &a), Err(E::Unconfirmed));
    assert_eq!(j.status(), Status::Uncertain(None));
    assert_eq!(j.append(&b, &a), Err(E::Fenced));
    drop(j);
    assert_eq!(d.open(&k, None).err(), Some(E::Incomplete));
    assert_eq!(Storage::new().reserve(&mut b, &k).err(), Some(E::Occupied));
}

#[test]
fn repeated_append_cost_and_exact_frame() {
    let d = Storage::new();
    let (mut b, k) = original();
    let mut j = d.reserve(&mut b, &k).unwrap();
    let t = std::time::Instant::now();
    let mut h = accept(&mut b, &k);
    let first = store(&mut j, &b, &h);
    for n in 1..=256 {
        h = add(&mut b, &h, n);
        assert!(matches!(j.append(&b, &h), Ok(Ack::Stored(_))));
    }
    let written = t.elapsed();
    drop(j);
    let [data, confirmation] = d.bytes();
    assert_eq!(data, b.capture(&h).unwrap().bytes);
    let t = std::time::Instant::now();
    let latest = d.open(&k, Some(&first)).unwrap();
    let cold = t.elapsed();
    assert_eq!(latest.history().len(), 257);
    assert_eq!(d.bytes(), [data.clone(), confirmation.clone()]);
    println!(
        "events=257 data_bytes={} control_bytes={} all_appends_ms={} cold_us={}",
        data.len(),
        confirmation.len(),
        written.as_millis(),
        cold.as_micros()
    );
}

#[test]
fn same_ledger_cannot_publish_a_different_work_or_reuse_positions() {
    let d = Storage::new();
    let (mut book, key) = original();
    let mut j = d.reserve(&mut book, &key).unwrap();
    let first = accept(&mut book, &key);
    let Event::Accepted(mut other) = book.history(&key.work).unwrap()[0].event().clone() else {
        panic!()
    };
    other.work.id = "other".into();
    other.operation = "admit-other".into();
    other.batch = "fall".into();
    let another = book.accept(other).unwrap();
    assert_eq!(j.append(&book, &another), Err(E::Foreign));
    let mark = store(&mut j, &book, &first);
    drop(j);
    let swapped = Key {
        ledger: key.ledger,
        work: another.work().clone(),
    };
    assert_eq!(d.open(&swapped, None).err(), Some(E::Foreign));
    assert_eq!(d.open(&swapped, Some(&mark)).err(), Some(E::Foreign));
    let files = d.files();
    File::options()
        .write(true)
        .open(&files[1])
        .unwrap()
        .set_len(2 * 1024 * 1024)
        .unwrap();
    assert_eq!(d.open(&key, None).err(), Some(E::Capacity));
}

#[test]
fn persisted_failed_result_and_current_source_are_distinct() {
    use attempts::*;
    use rebuild::{ArchiveReader, Fault, Observation, ObservationResult, Original};
    use std::cell::OnceCell;
    struct SourceBook {
        key: Key,
        plan: Admission,
        proof: OnceCell<Proof>,
        available: bool,
    }
    impl Reader for SourceBook {
        fn read(&self, s: &Source) -> Result<Proof, Issue> {
            self.proof
                .get()
                .filter(|p| &p.source == s)
                .cloned()
                .ok_or(Issue::Missing)
        }
        fn current(&self, _: &WorkId) -> Result<Artifact, Issue> {
            Err(Issue::Missing)
        }
    }
    impl ArchiveReader for SourceBook {
        fn admission(&self, w: &WorkId) -> Result<Original<Admission>, Issue> {
            assert_eq!(w, &self.key.work);
            Ok(Original {
                ledger: self.key.ledger,
                work: w.clone(),
                value: self.plan.clone(),
            })
        }
        fn read(&self, s: &Source) -> Result<Original<Observation>, Issue> {
            if !self.available {
                return Err(Issue::Denied);
            }
            let p = Reader::read(self, s)?;
            Ok(Original {
                ledger: self.key.ledger,
                work: self.key.work.clone(),
                value: Observation {
                    source: p.source,
                    actor: p.actor,
                    attempt: p.attempt.sequence(),
                    effect: p.effect,
                    subject: None,
                    result: ObservationResult::Failed(Failure::Input),
                },
            })
        }
        fn current(&self, _: &WorkId) -> Result<Original<Artifact>, Issue> {
            panic!("no product in this case")
        }
    }
    let d = Storage::new();
    let (mut b, key) = original();
    let mut j = d.reserve(&mut b, &key).unwrap();
    let h = accept(&mut b, &key);
    store(&mut j, &b, &h);
    let Event::Accepted(plan) = b.history(&key.work).unwrap()[0].event().clone() else {
        panic!()
    };
    let source = Evidence::new(SourceBook {
        key: key.clone(),
        plan,
        proof: OnceCell::new(),
        available: true,
    });
    let a = b
        .attempt(
            &h,
            Attempt {
                operation: "count".into(),
                step: "count".into(),
                actor: "worker".into(),
                effect: "run".into(),
                subject: None,
            },
            &source,
        )
        .unwrap();
    store(&mut j, &b, &a);
    let link = add(&mut b, &a, 1);
    store(&mut j, &b, &link);
    source
        .reader()
        .proof
        .set(Proof {
            source: Source {
                work: key.work.clone(),
                origin: origin(),
                position: 1,
                version: "v1".into(),
            },
            attempt: a.clone(),
            actor: "worker".into(),
            effect: "run".into(),
            subject: None,
            finding: Finding::Failed(Failure::Input),
        })
        .unwrap();
    let report = b
        .report(
            &link,
            Report {
                operation: "failed".into(),
                attempt: a,
                link: link.clone(),
            },
            &source,
        )
        .unwrap();
    let mark = store(&mut j, &b, &report);
    drop((j, b));
    let read = d.open(&key, Some(&mark)).unwrap();
    assert_eq!(read.audit(source.reader()).unwrap().reports, 1);
    let blocked = SourceBook {
        available: false,
        key,
        plan: source.reader().plan.clone(),
        proof: OnceCell::new(),
    };
    assert_eq!(read.audit(&blocked), Err(Fault::Evidence(Issue::Denied)));
    assert!(matches!(
        read.view().unwrap().progress(),
        Progress::Observed(_, Finding::Failed(Failure::Input))
    ));
}

#[path = "work_custody/limits.rs"]
mod limits;

#[test]
fn preparation_budget_is_not_the_event_count() {
    let (mut b, mut k) = original();
    for n in 1..=256 {
        k.work.id = format!("item-{n}");
        let d = Storage::new();
        let writer = d.reserve(&mut b, &k).unwrap();
        assert_eq!(writer.status(), Status::Ready);
    }
    let d = Storage::new();
    assert_eq!(d.reserve(&mut b, &k).err(), Some(E::Occupied));
    k.work.id = "next".into();
    assert_eq!(d.reserve(&mut b, &k).err(), Some(E::Capacity));
    assert_eq!(d.open(&k, None).err(), Some(E::Missing));
}

#[test]
fn known_loses_its_binding() {
    let d = Storage::new();
    let (mut b, k) = original();
    let mut j = d.reserve(&mut b, &k).unwrap();
    let h = accept(&mut b, &k);
    let last = store(&mut j, &b, &h);
    let record = d.files()[0].clone();
    fs::remove_file(record).unwrap();
    assert_eq!(j.append(&b, &h), Err(E::Unconfirmed));
    assert_eq!(j.status(), Status::Uncertain(Some(last)));
    assert_eq!(j.append(&b, &h), Err(E::Fenced));
}

#[test]
fn concurrent_readers_reject_crossed_authorities() {
    let d = Storage::new();
    let second = Storage::new();
    let (mut b, k) = original();
    let mut other = k.clone();
    other.work.id = "other".into();
    let mut j = d.reserve(&mut b, &k).unwrap();
    let mut j2 = second.reserve(&mut b, &other).unwrap();
    let h = accept(&mut b, &k);
    let Event::Accepted(mut plan) = b.history(&k.work).unwrap()[0].event().clone() else {
        panic!()
    };
    plan.work = other.work.clone();
    plan.operation = "second".into();
    plan.batch = "other".into();
    let h2 = b.accept(plan).unwrap();
    let last = store(&mut j, &b, &h);
    let last2 = store(&mut j2, &b, &h2);
    drop((j, j2));
    assert_eq!(
        load(&k, None, &d.data, &second.index).err(),
        Some(E::Foreign)
    );
    assert_eq!(
        load(&other, None, &second.data, &d.index).err(),
        Some(E::Foreign)
    );
    // 另一独立文件描述持有读锁时，可共享冷读，不能创建写者。
    d.data.try_lock_shared().unwrap();
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                assert_eq!(d.open(&k, None).unwrap().mark(), &last);
                assert_eq!(second.open(&other, None).unwrap().mark(), &last2);
            });
        }
        assert_eq!(d.reserve(&mut b, &k).err(), Some(E::Busy));
    });
    d.data.unlock().unwrap();
    assert_eq!(d.reserve(&mut b, &k).err(), Some(E::Occupied));
}

#[test]
fn exec_child_does_not_hold_the_work_lock() {
    use std::{
        env,
        io::{BufRead, BufReader, ErrorKind, Read, Write},
        os::unix::fs::MetadataExt,
        process::{Command, Stdio},
    };
    const IDS: &str = "HW05_EXEC_CHECK_IDS";
    const READY: &str = "checked four bindings";
    let identity = |m: &fs::Metadata| format!("{}-{}", m.dev(), m.ino());
    if let Some(raw) = env::var_os(IDS) {
        // 仅在单测子进程枚举自己的描述符。检查实际绑定，不能假定 fd 号不变。
        let ids = raw.to_str().unwrap().split(',').collect::<Vec<_>>();
        assert_eq!(ids.len(), 4);
        let mut inherited = [0u32; 4];
        for entry in fs::read_dir("/proc/self/fd").unwrap() {
            let metadata = match entry.and_then(|x| fs::metadata(x.path())) {
                Ok(m) => m,
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) => panic!("无法核实子进程描述符类型 {:?}", e.kind()),
            };
            let actual = identity(&metadata);
            if let Some(i) = ids.iter().position(|id| *id == actual) {
                inherited[i] += 1;
            }
        }
        assert_eq!(inherited, [0; 4], "保管描述符跨 exec 泄漏");
        println!("\n{READY}");
        std::io::stdout().flush().unwrap();
        let mut end = [0; 1];
        assert_eq!(std::io::stdin().read(&mut end).unwrap(), 0);
        return;
    }
    let d = Storage::new();
    let (mut b, k) = original();
    let mut j = d.reserve(&mut b, &k).unwrap();
    let h = accept(&mut b, &k);
    let last = store(&mut j, &b, &h);
    let [data, control] = d.files();
    let ids = [
        d.data.metadata().unwrap(),
        d.index.metadata().unwrap(),
        fs::metadata(data).unwrap(),
        fs::metadata(control).unwrap(),
    ]
    .map(|m| identity(&m));
    let mut child = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "exec_child_does_not_hold_the_work_lock",
            "--test-threads=1",
            "--nocapture",
        ])
        .env(IDS, ids.join(","))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // 必须先完成子进程检查。若先 drop，主动解锁可能掩盖描述符继承。
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let checked = output.by_ref().lines().any(|line| line.unwrap() == READY);
    let during = d.open(&k, None).err();
    drop(j);
    let loaded = d.open(&k, Some(&last));
    let active = child.try_wait().unwrap().is_none();
    // wait 会关闭子进程的标准输入，结束上面的等待。
    let status = child.wait().unwrap();
    assert!(checked && active && status.success());
    assert_eq!(during, Some(E::Busy));
    assert_eq!(loaded.unwrap().mark(), &last);
}
#[path = "work_custody/series.rs"]
mod series;
