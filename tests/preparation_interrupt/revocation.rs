//! At the trusted recorder boundary, pause after confirm returns and before
//! AI makes its send decision. No production callbacks need this wrapper.
use super::*;
use tokio::sync::Notify;

#[derive(Default)]
struct Window {
    confirmed: Notify,
    resume: Notify,
}

struct Boundary<'a>(&'a mut Gate<Audit>, Arc<Window>);
struct Paused(Arc<dyn Recorder>, Arc<Window>);

impl Recording for Boundary<'_> {
    fn bind(&mut self, site: Sampling<'_>) -> Result<Arc<dyn Recorder>, Failure> {
        Ok(Arc::new(Paused(self.0.bind(site)?, self.1.clone())))
    }
}

#[async_trait::async_trait]
impl Recorder for Paused {
    fn finished_with_transport(&self, outcome: ai::Outcome<'_>, facts: &[ai::Transport]) {
        self.0.finished_with_transport(outcome, facts);
    }

    async fn record(&self, p: ai::Prepared<'_>) -> Result<(), CallError> {
        self.0.record(p).await
    }
    async fn record_attempt(
        &self,
        input: ai::Request<'_>,
        prepared: ai::Prepared<'_>,
    ) -> Result<(), CallError> {
        self.0.record_attempt(input, prepared).await?;
        self.1.confirmed.notify_one();
        self.1.resume.notified().await;
        Ok(())
    }
}

fn check_notice(audit: &Audit, cancel: bool) {
    let [report] = audit.reports.as_slice() else {
        panic!("expected one binding")
    };
    let [(site, _, call, number)] = audit.intents.as_slice() else {
        panic!("expected one preparation")
    };
    assert!(report.site() == *site);
    assert_eq!(*number, 1);
    let Observation::Reported { outcome, attempts } = report.read() else {
        panic!("original recorder missed the outcome, cancel={cancel}")
    };
    assert_eq!(outcome.call_id, call);
    assert_eq!(outcome.attempts, 1);
    assert_eq!(
        outcome.result,
        Err(if cancel {
            CallError::Cancelled
        } else {
            CallError::Unavailable
        })
    );
    assert_eq!(outcome.usage, &ai::Usage::default());
    assert_eq!(attempts, [ai::Transport::Unknown]);
}

#[test]
fn revocation_waits_for_handoff_even_between_confirm_and_send() {
    Worker::run(|worker| async move {
        for cancel in [false, true] {
            let audit = Audit::default();
            let policy = audit.host.permit.clone();
            let lease = policy.lease().unwrap();
            let (_roots, journal) = Roots::new();
            let mut gate = Gate::new(&worker, lease, journal, audit);
            let wire = Wire::default();
            let opts = ai::CallOptions::with_adapter(wire.clone());
            let stop = opts.cancellation.clone();
            let window = Arc::new(Window::default());
            let mut recording = Boundary(&mut gate, window.clone());
            let mut revocation = std::pin::pin!(policy.revoke());
            let mut poll = || {
                revocation
                    .as_mut()
                    .poll(&mut Context::from_waker(Waker::noop()))
            };
            let request = async {
                window.confirmed.notified().await;
                assert_eq!(wire.0.load(Ordering::SeqCst), 0);
                let early = poll().is_ready();
                assert!(policy.lease().is_none());
                if cancel {
                    stop.cancel();
                }
                window.resume.notify_one();
                early
            };
            let mut visit = Visit::start();
            let (exit, revoked_before_send) = timeout(WAIT, async {
                tokio::join!(visit.run(&mut recording, opts), request)
            })
            .await
            .unwrap();
            assert_eq!(wire.0.load(Ordering::SeqCst), usize::from(!cancel));
            assert!(!revoked_before_send, "policy changed before send");
            assert!(poll().is_pending());
            if cancel {
                assert_eq!(exit, Exit::Failed(Failure::Cancelled));
            } else {
                assert_eq!(exit, Exit::Failed(Failure::Model(CallError::Unavailable)));
            }
            let retired = gate.retire().await.unwrap();
            assert_eq!(retired.failure, None);
            assert_eq!(retired.authority.receipts.len(), 1);
            visit.release();
            timeout(WAIT, revocation).await.unwrap();
            check_notice(&retired.authority, cancel);
            assert!(policy.lease().is_none());
        }
    })
    .unwrap();
}

#[test]
fn losing_a_revocation_waiter_never_reopens_admission() {
    Worker::run(|_| async move {
        let (_, policy) = Source::pair(ASSEMBLY);
        let first = policy.lease().unwrap();
        let second = policy.lease().unwrap();
        {
            let mut revoke = std::pin::pin!(policy.revoke());
            assert!(
                revoke
                    .as_mut()
                    .poll(&mut Context::from_waker(Waker::noop()))
                    .is_pending()
            );
        }
        // The writer is no longer queued; the generation must still be closed.
        assert!(policy.lease().is_none());
        drop(first);
        let mut revoke = std::pin::pin!(policy.revoke());
        assert!(
            revoke
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
                .is_pending()
        );
        drop(second);
        timeout(WAIT, revoke).await.unwrap();
        policy.revoke().await;
        assert!(policy.lease().is_none());
        assert!(Source::pair(ASSEMBLY).1.lease().is_some());
    })
    .unwrap();
}

#[test]
fn replacing_the_permission_cannot_use_the_original_authority() {
    Worker::run(|worker| async move {
        for closed in [false, true] {
            let audit = Audit::default();
            if closed {
                audit.host.permit.revoke().await;
            }
            let (_, replacement) = Source::pair(ASSEMBLY);
            let (_roots, journal) = Roots::new();
            let mut gate = Gate::new(&worker, replacement.lease().unwrap(), journal, audit);
            let wire = Wire::default();
            let mut visit = Visit::start();
            let exit = visit
                .run(&mut gate, ai::CallOptions::with_adapter(wire.clone()))
                .await;
            let retired = gate.retire().await.unwrap();
            visit.release();
            assert_eq!(exit, Exit::Failed(Failure::Policy));
            assert_eq!(retired.failure, Some(Fault::Bind(Refusal::Policy)));
            assert_eq!(retired.authority.observations.load(Ordering::SeqCst), 0);
            assert_eq!(retired.authority.binds, 0);
            assert_eq!(retired.journal.confirmed().count, 0);
            assert_eq!(wire.0.load(Ordering::SeqCst), 0);
        }
    })
    .unwrap();
}

#[test]
fn racing_lease_cannot_outlive_completed_revoke() {
    Worker::run(|_| async move {
        for _ in 0..32 {
            let host = Host::default();
            let permit = host.permit.clone();
            let start = Arc::new(std::sync::Barrier::new(2));
            let peer = start.clone();
            let racing = std::thread::spawn(move || {
                peer.wait();
                permit.lease()
            });
            start.wait();
            let mut revoked = std::pin::pin!(host.permit.revoke());
            let completed = revoked
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
                .is_ready();
            let decision = racing.join().unwrap();
            assert!(!completed || decision.is_none());
            assert!(host.permit.lease().is_none());
            drop(decision);
            if !completed {
                timeout(WAIT, revoked).await.unwrap();
            }
        }
    })
    .unwrap();
}
