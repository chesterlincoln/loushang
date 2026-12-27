//! 在第一次展示后、决定落盘前改变外部条件。
use super::*;
use loushang::{ai::ToolCall, harness::State};

#[tokio::test]
async fn recheck_loses_read_or_crosses_deadline() {
    for delay in [false, true] {
        let mut p = Archive::new("甲");
        let mut h = Host::default();
        let revoked = h.read_revoked.clone();
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let hits = calls.clone();
        p.on_impact = Some(Box::new(move |_| {
            if hits.fetch_add(1, Ordering::SeqCst) == 1 {
                if delay {
                    // 同步产品阻塞了本地 worker，必须在返回后另核精确期限。
                    std::thread::sleep(Duration::from_millis(1010));
                } else {
                    revoked.store(true, Ordering::SeqCst);
                }
            }
        }));
        stopped(
            run(&mut p, &mut h, "一", if delay { 1 } else { 15 }).await,
            &p,
            Failure::Policy,
        );
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(h.bodies.len(), 1);
    }
}

async fn answer(
    s: &mut Session,
    p: &mut Archive,
    h: &mut Host,
    c: &ToolCall,
) -> Result<String, Failure> {
    Run {
        session: s,
        product: p,
        ui: h,
        approval_timeout: Duration::from_secs(15),
    }
    .handle(c, &Cancellation::new())
    .await
    .map(|out| out.content)
}

#[tokio::test]
async fn retarget_in_same_session_requires_new_consent() {
    let mut p = Archive::new("甲");
    let mut h = Host::default();
    let (dir, mut s, first) = prepare(&p, "一").unwrap();
    // 界面丢失应答，旧答复仍被模拟宿主保留。
    h.fault = Fault::Detach;
    assert_eq!(
        answer(&mut s, &mut p, &mut h, &first).await,
        Err(Failure::Policy)
    );
    assert!(h.stale.is_some());
    assert_eq!(s.state(), &State::Idle);
    p.retarget("乙");
    h.fault = Fault::None;
    let second = archive::request(&mut s, &p, "two", "二").unwrap();
    assert_eq!(
        answer(&mut s, &mut p, &mut h, &second).await,
        Err(Failure::Policy)
    );
    assert!(p.saved.is_empty());
    assert_eq!(h.bodies.len(), 1);
    let third = archive::request(&mut s, &p, "three", "二").unwrap();
    assert_eq!(
        answer(&mut s, &mut p, &mut h, &third).await.unwrap(),
        "已记录"
    );
    assert_eq!(
        h.bodies,
        [
            ("甲".into(), first.arguments),
            ("乙".into(), third.arguments.clone())
        ]
    );
    assert_eq!(p.saved, [("乙".into(), third)]);
    let b = s.binding().clone();
    drop(s);
    let reopened = Session::open(dir.path(), b).unwrap();
    verify_records(reopened.since(0).unwrap());
    drop(reopened);
    dir.close().unwrap();
}

fn verify_records(entries: &[Entry]) {
    let proposals: Vec<_> = entries
        .iter()
        .filter_map(|e| {
            if let Action::Propose { version, call, .. } = &e.action {
                Some((e.sequence, version, call))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(proposals.len(), 3);
    let (id, v, key) = proposals[2];
    assert_ne!(v, proposals[0].1);
    assert_ne!(key, proposals[1].2);
    let facts: Vec<_> = entries
        .iter()
        .map(|e| &e.action)
        .filter(|a| matches!(a, Action::Decide { .. } | Action::Result { .. }))
        .collect();
    assert!(matches!(&facts[..],[
        Action::Decide{approve:true,proposal,version,..},
        Action::Result{call,content,failed:false}
    ] if *proposal==id && version==v && call==key && content=="已记录"));
}

#[tokio::test]
async fn dropped_presenter_does_not_restore_pending_approval() {
    let mut p = Archive::new("甲");
    let mut h = Host {
        fault: Fault::Hang,
        ..Host::default()
    };
    let (dir, mut s, c) = prepare(&p, "一").unwrap();
    tokio::select! {
        biased;
        _=answer(&mut s,&mut p,&mut h,&c)=>panic!("expected pending"),
        _=tokio::task::yield_now()=>{}
    }
    assert!(h.stale.is_some());
    assert_eq!(s.state(), &State::Pending(3));
    let b = s.binding().clone();
    drop(s);
    let mut reopened = Session::open(dir.path(), b).unwrap();
    assert_eq!(reopened.state(), &State::Idle);
    assert_eq!(
        answer(&mut reopened, &mut p, &mut h, &c).await,
        Err(Failure::Policy)
    );
    assert!(p.saved.is_empty());
    assert!(
        !reopened
            .since(0)
            .unwrap()
            .iter()
            .any(|e| matches!(e.action, Action::Decide { .. } | Action::Result { .. }))
    );
    drop(reopened);
    dir.close().unwrap();
}
