use super::*;

#[tokio::test]
async fn distinct_manual_ids_with_the_same_payload_require_separate_approvals() {
    for width in [2, 1] {
        manual_batches(width).await;
    }
}

async fn manual_batches(width: usize) {
    let dir = directory();
    let mut s = Session::open(dir.path(), binding("manual")).unwrap();
    let mut p = Notes::default();
    let mut ui = Owner::default();
    let calls = [call("A", 4), call("B", 4)];
    assert_eq!(calls[0].arguments, calls[1].arguments);
    let keys = calls.each_ref().map(|c| call_key(&p, c).unwrap());
    assert_ne!(keys[0], keys[1]);
    s.apply("ask", begin()).unwrap();
    for (i, group) in calls.chunks(width).enumerate() {
        let r = s.apply(&format!("batch/{i}"), batch(&p, group)).unwrap();
        assert!(r.fresh && !r.permits_execution());
        ui.committed(&s.since(r.sequence - 1).unwrap()[0]);
        for (j, c) in group.iter().enumerate() {
            let n = i * width + j;
            let at = s.since(0).unwrap().len() as u64;
            let out = run(&mut s, &mut p, &mut ui)
                .handle(c, &Cancellation::new())
                .await
                .unwrap();
            assert!(!out.failed);
            assert_eq!(ui.approved, n + 1);
            assert_eq!(p.entered, ["A", "B"][..=n]);
            verify_pair(s.since(at).unwrap(), &keys[n]);
        }
    }
    s.apply(
        "finish",
        Action::Finish {
            success: true,
            reason: "saved".into(),
        },
    )
    .unwrap();
    let original = s.since(0).unwrap().to_vec();
    for reopened in [false, true] {
        if reopened {
            drop(s);
            s = Session::open(dir.path(), binding("manual")).unwrap();
        }
        for e in &original {
            let old = s.apply(&e.op, e.action.clone()).unwrap();
            assert_eq!(old.sequence, e.sequence);
            assert!(!old.fresh && !old.permits_execution());
        }
        assert!(matches!(s.take_execution(), Err(Error::State)));
        for c in &calls {
            assert!(matches!(
                run(&mut s, &mut p, &mut ui)
                    .handle(c, &Cancellation::new())
                    .await,
                Err(Failure::Policy)
            ));
        }
        assert_eq!(s.state(), &State::Idle);
        assert_eq!(s.since(0).unwrap(), original);
        assert_eq!(ui.approved, 2);
        assert_eq!(p.entered, ["A", "B"]);
        println!(
            "manual width={width} reopened={reopened} approvals={} executions={:?} paired=2 replayed={} permits=0",
            ui.approved,
            p.entered,
            original.len()
        );
    }
}

fn verify_pair(entries: &[Entry], key: &str) {
    let [offer, decision, result] = entries else {
        panic!("{entries:?}")
    };
    assert!(matches!(&offer.action,Action::Propose{call,version,..} if call==key && version==key));
    assert!(
        matches!(&decision.action,Action::Decide{proposal,approve:true,version,..} if *proposal==offer.sequence && version==key)
    );
    assert!(
        matches!(&result.action,Action::Result{call,failed:false,content} if call==key && content=="saved")
    );
}

#[tokio::test]
async fn driver_checks_a_generated_digest_against_opaque_history() {
    let mut p = Notes::default();
    let key = call_key(&p, &call("op0", 0)).unwrap();
    let prefix = key.split_once('.').unwrap().0;
    for collision in [true, false] {
        let dir = directory();
        let mut s = Session::open(dir.path(), binding("driver")).unwrap();
        let mut ui = Owner::default();
        let count = Arc::new(AtomicUsize::new(0));
        let mut names = vec!["local.one".to_string(), "local.two".to_string()];
        if collision {
            names.push(format!("{prefix}.local"));
        }
        s.apply("q", begin()).unwrap();
        s.apply(
            "local",
            Action::Assistant {
                text: String::new(),
                calls: names,
            },
        )
        .unwrap();
        s.recover().unwrap();
        let Start::Finished(report) = run(&mut s, &mut p, &mut ui)
            .start("go", "save", turn(Case::Exact, count.clone()))
            .await
            .unwrap()
        else {
            panic!()
        };
        let expected = if collision { 0 } else { 2 };
        assert_eq!(
            report.exit,
            if collision {
                Exit::Failed(Failure::Duplicate)
            } else {
                Exit::Complete
            }
        );
        assert_eq!(count.load(SeqCst), if collision { 1 } else { 2 });
        assert_eq!(ui.approved, expected);
        assert_eq!(p.entered.len(), expected);
        println!(
            "Driver digest_prefix_collision={collision} exit={:?} approvals={} executions={}",
            report.exit,
            ui.approved,
            p.entered.len()
        );
        p.entered.clear();
    }
}
