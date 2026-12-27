use super::*;

fn plan(w: &Workspace) -> Plan {
    w.plan(Operation::Write {
        path: "config".into(),
        text: "ours".into(),
    })
    .unwrap()
}
fn unlocked(root: &std::path::Path) {
    for name in ["config", "reference"] {
        fs::File::open(root.join(name)).unwrap().try_lock().unwrap();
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
                } else {
                    fs::write(actual, "theirs").unwrap();
                }
                None
            }),
        );
        let result = w.execute(proposal, &Cancellation::new()).await;
        let text = fs::read_to_string(&target).unwrap();
        eprintln!("replace {replace} result {result:?} remaining {text}");
        assert_eq!(result, Err(Error::Conflict));
        assert_eq!(text, if replace { "config" } else { "theirs" });
        old.try_lock().unwrap();
        drop(old);
        unlocked(dir.path());
    }
}

#[tokio::test]
async fn final_read_failure_or_cancellation_releases_every_lock() {
    for cancel in [false, true] {
        let (dir, mut w) = fixture();
        let token = Cancellation::new();
        let signal = token.clone();
        let proposal = plan(&w);
        schedule(
            7,
            Box::new(move |_| {
                if cancel {
                    signal.cancel();
                    None
                } else {
                    Some((b"con", io::ErrorKind::Other))
                }
            }),
        );
        let expected = if cancel { Error::Cancelled } else { Error::Io };
        assert_eq!(w.execute(proposal, &token).await, Err(expected));
        assert_eq!(
            fs::read_to_string(dir.path().join("config")).unwrap(),
            "config"
        );
        unlocked(dir.path());
    }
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
