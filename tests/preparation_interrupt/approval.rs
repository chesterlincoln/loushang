//! 宿主持有本次任务的会话与装配，直到 Run 退出且提交已经交还。
use super::*;
use loushang::harness::{Error as SessionError, State};
use std::sync::Mutex;

struct Host {
    session: Session,
    binding: Binding,
    root: TempDir,
    product: Search,
    ui: Search,
}

impl Host {
    fn new() -> Self {
        let root = private();
        let binding = Binding {
            session: "itinerary".into(),
            product: "search".into(),
            workspace: "tickets".into(),
            model: model().id().to_string(),
        };
        Self {
            session: Session::open(root.path(), binding.clone()).unwrap(),
            root,
            binding,
            product: Search,
            ui: Search,
        }
    }

    async fn ask(&mut self, gate: &mut dyn Recording, options: ai::CallOptions) -> Exit {
        let mut turn = Turn::new(model());
        turn.options = options;
        let Start::Finished(report) = (Run {
            session: &mut self.session,
            product: &mut self.product,
            ui: &mut self.ui,
            approval_timeout: WAIT,
        })
        .start_recorded("search", "下周的高铁票", turn, gate)
        .await
        .unwrap() else {
            panic!("unexpected replay")
        };
        report.exit
    }
}

struct Permit {
    site: [u8; 32],
    pause: Option<(oneshot::Sender<()>, mpsc::Receiver<()>)>,
    audit: Audit,
}

impl Authority for Permit {
    fn source(&self) -> &Source {
        self.audit.source()
    }
    fn observe(&self, sample: &Sampling<'_>) -> Result<Evidence, Refusal> {
        self.audit.observe(sample)
    }
    fn bind(&mut self, site: Sampling<'_>, facts: Evidence) -> Result<Site, Refusal> {
        self.audit.bind(site, facts)?;
        Site::new(self.site)
    }
    fn intent(
        &mut self,
        site: Site,
        before: Checkpoint,
        input: &Projection,
    ) -> Result<(), Refusal> {
        self.audit.intent(site, before, input)?;
        if let Some((entered, wait)) = self.pause.take() {
            entered.send(()).unwrap();
            wait.recv_timeout(2 * WAIT).unwrap();
        }
        Ok(())
    }
    fn confirm(&mut self, site: Site, at: Checkpoint, input: &Projection) -> Result<(), Refusal> {
        self.audit.confirm(site, at, input)
    }
}

#[test]
fn cancellation_in_intent_keeps_session_and_journal_exclusive_until_handoff() {
    Worker::run(|worker| async move {
        let audit = Audit::default();
        let lease = audit.host.permit.lease().unwrap();
        let mut host = Host::new();
        let (roots, journal) = Roots::new();
        let floor = journal.confirmed();
        let (signal, entered) = oneshot::channel();
        let (release, wait) = mpsc::channel();
        let mut gate = Gate::new(
            &worker,
            lease,
            journal,
            Permit {
                site: [73; 32],
                pause: Some((signal, wait)),
                audit,
            },
        );
        let wire = Wire::default();
        let options = ai::CallOptions::with_adapter(wire.clone());
        let cancel = options.cancellation.clone();
        let interrupt = async {
            entered.await.unwrap();
            cancel.cancel();
        };
        let (exit, ()) = timeout(WAIT, async {
            tokio::join!(host.ask(&mut gate, options), interrupt)
        })
        .await
        .unwrap();
        assert_eq!(exit, Exit::Failed(Failure::Cancelled));
        assert_eq!(host.session.state(), &State::Idle);

        // Run 已经返回。独立打开原目录和会话，在 intent 仍阻塞时探测接管。
        let (data, control) = roots.open();
        let mut retiring = std::pin::pin!(gate.retire());
        assert!(
            retiring
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
                .is_pending()
        );
        assert!(matches!(
            Session::open(host.root.path(), host.binding.clone()),
            Err(SessionError::Busy)
        ));
        assert!(matches!(
            Journal::resume(SOURCE, floor, &data, &control),
            Err(journal::Error::Busy)
        ));
        assert_eq!(wire.0.load(Ordering::SeqCst), 0);
        release.send(()).unwrap();
        let done = timeout(WAIT, retiring).await.unwrap().unwrap();
        assert!(matches!(done.failure, Some(Fault::Interrupted)));
        assert_eq!(wire.0.load(Ordering::SeqCst), 0);
        let audit = &done.authority.audit;
        assert_eq!(audit.binds, 1);
        assert_eq!(audit.intents.len(), 1);
        let (site, before, id, attempt) = &audit.intents[0];
        assert!(site.id() == [73; 32] && *before == floor && *attempt == 1);
        let tip = done.journal.confirmed();
        assert_eq!(tip.count, 1);
        assert!(audit.receipts == [tip]);
        drop(done.journal);
        drop(host.session);

        // 原件可再次核验。无论本地追加多晚完成，都不能据此重发。
        let next = Session::open(host.root.path(), host.binding).unwrap();
        assert_eq!(next.state(), &State::Idle);
        let history = journal::inspect(SOURCE, floor, &data, &control).unwrap();
        assert!(history.observed() == tip);
        let recovered = history.read(tip).unwrap();
        assert!(recovered.site() == site.id() && recovered.input().call_id() == id);
    })
    .unwrap();
}

#[test]
fn zero_site_never_grants_a_recorder_or_reaches_intent() {
    Worker::run(|worker| async move {
        let audit = Audit::default();
        let lease = audit.host.permit.lease().unwrap();
        let mut host = Host::new();
        let (_roots, journal) = Roots::new();
        let floor = journal.confirmed();
        let mut gate = Gate::new(
            &worker,
            lease,
            journal,
            Permit {
                site: [0; 32],
                pause: None,
                audit,
            },
        );
        let wire = Wire::default();
        let exit = host
            .ask(&mut gate, ai::CallOptions::with_adapter(wire.clone()))
            .await;
        assert_eq!(exit, Exit::Failed(Failure::Policy));
        let done = gate.retire().await.unwrap();
        // D4 在授权端口构造 Site 时拒绝全零，门保留该策略拒绝。
        assert_eq!(done.failure, Some(Fault::Bind(Refusal::Policy)));
        assert_eq!(done.authority.audit.binds, 1);
        assert!(done.authority.audit.intents.is_empty());
        assert!(done.authority.audit.receipts.is_empty());
        assert!(done.journal.confirmed() == floor);
        assert_eq!(wire.0.load(Ordering::SeqCst), 0);
    })
    .unwrap();
}

#[derive(Default)]
struct Retry {
    prepared: AtomicUsize,
    sent: Mutex<Vec<Vec<u8>>>,
}

#[async_trait::async_trait]
impl ai::Adapter for Retry {
    fn prepare(&self, _: ai::Request<'_>) -> Result<Value, CallError> {
        let nonce = self.prepared.fetch_add(1, Ordering::SeqCst) + 1;
        Ok(json!({"query":"下周的高铁票", "nonce":nonce}))
    }
    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), CallError> {
        {
            let mut sent = self.sent.lock().unwrap();
            sent.push(serde_json::to_vec(body).unwrap());
            if sent.len() == 1 {
                return Err(CallError::Unavailable);
            }
        }
        out.emit(ai::Part::Text("高铁票".into())).await?;
        out.emit(ai::Part::End(ai::Stop::Complete)).await
    }
}

#[test]
fn retry_preserves_each_distinct_wire_body_at_its_own_checkpoint() {
    Worker::run(|worker| async move {
        let audit = Audit::default();
        let lease = audit.host.permit.lease().unwrap();
        let mut host = Host::new();
        let (roots, journal) = Roots::new();
        let floor = journal.confirmed();
        let mut gate = Gate::new(&worker, lease, journal, audit);
        let wire = Arc::new(Retry::default());
        let options = ai::CallOptions {
            adapter: Some(wire.clone()),
            max_attempts: 2,
            ..Default::default()
        };
        assert_eq!(host.ask(&mut gate, options).await, Exit::Complete);
        let done = gate.retire().await.unwrap();
        assert!(done.failure.is_none());
        let audit = done.authority;
        assert_eq!(audit.binds, 1);
        assert_eq!(audit.intents.len(), 2);
        let [first, second] = audit.receipts[..] else {
            panic!("expected two confirmations")
        };
        assert_eq!((first.count, second.count), (1, 2));
        assert!(done.journal.confirmed() == second);
        drop(done.journal);
        let (data, control) = roots.open();
        let history = journal::inspect(SOURCE, floor, &data, &control).unwrap();
        assert!(history.observed() == second);
        let original = history.read(first).unwrap();
        let retry = history.read(second).unwrap();
        assert!(original.site() == retry.site());
        assert!(original.input().call_id() == retry.input().call_id());
        assert!(original.input().logical() == retry.input().logical());
        assert_eq!(wire.prepared.load(Ordering::SeqCst), 2);
        let sent = wire.sent.lock().unwrap();
        assert_eq!(sent.len(), 2);
        assert!(sent[0] != sent[1]);
        for (i, snapshot) in [original, retry].iter().enumerate() {
            let (site, before, call_id, n) = &audit.intents[i];
            assert!(*before == [floor, first][i] && site.id() == snapshot.site());
            let input = snapshot.input();
            assert!(input.call_id() == call_id && input.attempt() == *n);
            assert_eq!(usize::from(*n), i + 1);
            assert!(input.prepared() == sent[i]);
            let body: Value = serde_json::from_slice(input.prepared()).unwrap();
            assert_eq!(body["nonce"], i + 1);
        }
    })
    .unwrap();
}
