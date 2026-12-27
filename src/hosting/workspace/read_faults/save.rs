use super::{super::tests::available, *};

fn plan(w: &Workspace) -> Plan {
    w.plan(write("ours")).unwrap()
}
fn unlocked(root: &Path) {
    assert!(NEXT.take().is_none());
    for name in ["config", "reference"] {
        available(&File::open(root.join(name)).unwrap());
    }
    assert_eq!(fs::read_dir(root).unwrap().count(), 2);
}
#[tokio::test]
async fn preserve_during_last_dependency() {
    for replace in [false, true] {
        let (dir, mut w) = fixture();
        let proposal = plan(&w);
        let target = dir.path().join("config");
        let old = fs::File::open(&target).unwrap();
        let actual = target.clone();
        schedule(
            6,
            Box::new(move |file| {
                assert_eq!(
                    file.metadata().unwrap().ino(),
                    fs::metadata(actual.with_file_name("reference"))
                        .unwrap()
                        .ino()
                );
                if replace {
                    let next = actual.with_file_name("fresh");
                    fs::write(&next, "config").unwrap();
                    fs::rename(next, &actual).unwrap();
                    // A same-text identity conflict must win over any later
                    // failure while revisiting the parent.
                    schedule(
                        1,
                        Box::new(|_| {
                            trials::on_reopen(Some(Box::new(|_| true)));
                            None
                        }),
                    );
                } else {
                    fs::write(actual, "theirs").unwrap();
                }
                None
            }),
        );
        let result = w.execute(proposal, &Cancellation::new()).await;
        trials::on_reopen(None);
        let text = fs::read_to_string(&target).unwrap();
        eprintln!("replace {replace} result {result:?} remaining {text}");
        assert_eq!(result, Err(Error::Conflict));
        assert_eq!(text, if replace { "config" } else { "theirs" });
        available(&old);
        unlocked(dir.path());
    }
}

#[tokio::test]
async fn final_read_failure_or_cancellation_releases_every_lock() {
    for (fault, expected) in [
        (Some(io::ErrorKind::Other), Error::Io),
        (Some(io::ErrorKind::PermissionDenied), Error::Denied),
        (None, Error::Cancelled),
    ] {
        let (dir, mut w) = fixture();
        let token = Cancellation::new();
        let signal = token.clone();
        let proposal = plan(&w);
        schedule(
            7,
            Box::new(move |_| {
                signal.cancel();
                fault.map(|kind| (b"\xff".as_slice(), kind))
            }),
        );
        assert_eq!(w.execute(proposal, &token).await, Err(expected));
        assert_eq!(
            fs::read_to_string(dir.path().join("config")).unwrap(),
            "config"
        );
        unlocked(dir.path());
    }
}

#[tokio::test]
async fn invalid_or_oversized_target_fails_before_comparison() {
    for (bytes, expected) in [
        (vec![0xff], Error::Denied),
        (vec![0], Error::Denied),
        (vec![b'x'; MAX_FILE + 1], Error::Limit),
    ] {
        let (dir, mut w) = fixture();
        let target = dir.path().join("config");
        let actual = target.clone();
        let proposal = plan(&w);
        let saved = bytes.clone();
        schedule(
            6,
            Box::new(move |_| {
                fs::write(actual, saved).unwrap();
                None
            }),
        );
        let result = w.execute(proposal, &Cancellation::new()).await;
        assert_eq!(result, Err(expected));
        assert_eq!(fs::read(target).unwrap(), bytes);
        unlocked(dir.path());
    }
}

#[tokio::test]
async fn name_changed_after_the_final_body_read() {
    let (dir, mut w) = fixture();
    let proposal = plan(&w);
    let target = dir.path().join("config");
    let actual = target.clone();
    let old = File::open(&target).unwrap();
    schedule(
        7,
        Box::new(move |_| {
            let mut pending = Some(actual);
            trials::on_reopen(Some(Box::new(move |_| {
                if let Some(name) = pending.take() {
                    let next = name.with_file_name("new");
                    fs::write(&next, "config").unwrap();
                    fs::rename(next, name).unwrap();
                }
                false
            })));
            None
        }),
    );
    let result = w.execute(proposal, &Cancellation::new()).await;
    trials::on_reopen(None);
    assert_eq!(result, Err(Error::Conflict));
    assert_eq!(fs::read_to_string(&target).unwrap(), "config");
    assert_ne!(
        old.metadata().unwrap().ino(),
        target.metadata().unwrap().ino()
    );
    available(&old);
    unlocked(dir.path());
}

#[tokio::test]
async fn revocation_during_target_read_stops_publication_and_further_use() {
    let (dir, standalone) = fixture();
    let state = tempfile::tempdir().unwrap();
    let owner = WorkspaceRoots::initialize(dir.path(), state.path().join("active"), &[]).unwrap();
    let grants = standalone
        .files()
        .map(|path| Grant {
            path: path.to_owned(),
            writable: standalone.writable(path),
        })
        .collect();
    let mut w = owner.workspace_files(grants).unwrap();
    let proposal = plan(&w);
    let stop = owner.clone();
    schedule(
        7,
        Box::new(move |_| {
            stop.revoke();
            None
        }),
    );
    assert_eq!(
        w.execute(proposal, &Cancellation::new()).await,
        Err(Error::Conflict)
    );
    assert_eq!(w.read("config"), Err(Error::Conflict));
    assert_eq!(
        fs::read_to_string(dir.path().join("config")).unwrap(),
        "config"
    );
    drop(w);
    assert!(owner.try_release().is_ok());
    unlocked(dir.path());
}

#[tokio::test]
async fn document_remaining_uncooperative_gap() {
    let (dir, mut w) = fixture();
    let target = dir.path().join("config");
    let late = target.clone();
    let saved = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let event = saved.clone();
    trials::install(Some(Box::new(move |stage| {
        if matches!(stage, trials::Event::BeforeReplace) {
            fs::write(&late, "late").unwrap();
            event.store(true, std::sync::atomic::Ordering::Release);
        }
        false
    })));
    let result = w.execute(plan(&w), &Cancellation::new()).await;
    trials::take();
    assert!(saved.load(std::sync::atomic::Ordering::Acquire));
    let remaining = fs::read_to_string(target).unwrap();
    eprintln!("uncooperative last gap {result:?} remaining {remaining}");
    // 观察局限，若将来实现更强保全，仍允许拒绝该提案。
    match result {
        Ok(Effect::Written { .. }) => assert_eq!(remaining, "ours"),
        Err(Error::Conflict) => assert_eq!(remaining, "late"),
        other => panic!("{other:?}"),
    }
    unlocked(dir.path());
}
