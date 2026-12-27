//! 只有负例故意破坏转交链或重用 Site。准备、通知和取消来自真实 SDK。
use loushang::{
    agent::{Exit, Failure},
    ai::{self, CallError, Recorder},
    harness::{
        governance::{Recording, Sampling},
        model_input::{
            gate::{Fault, Gate, Worker},
            journal::{self, Error, Journal},
        },
    },
};
use std::{
    sync::{Arc, mpsc},
    task::{Context, Waker},
    time::Duration,
};
use tokio::{sync::oneshot, time::timeout};

#[path = "invocation_errors/host.rs"]
mod host;
use host::{Audit, Host, gate};

const WAIT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Defect {
    Missing,
    Duplicate,
    StaleRecorder,
    WrongCall,
}

struct Wiring<'a> {
    gate: &'a mut Gate<Audit>,
    defect: Defect,
    previous: Option<Arc<dyn Recorder>>,
}

impl Recording for Wiring<'_> {
    fn bind(&mut self, sample: Sampling<'_>) -> Result<Arc<dyn Recorder>, Failure> {
        let current = self.gate.bind(sample)?;
        if self.defect == Defect::StaleRecorder && self.previous.is_none() {
            self.previous = Some(current.clone());
            return Ok(current);
        }
        Ok(Arc::new(Broken {
            current,
            defect: self.defect,
            previous: self.previous.take(),
        }))
    }
}

struct Broken {
    current: Arc<dyn Recorder>,
    defect: Defect,
    previous: Option<Arc<dyn Recorder>>,
}

#[async_trait::async_trait]
impl Recorder for Broken {
    async fn record(&self, _: ai::Prepared<'_>) -> Result<(), CallError> {
        Err(CallError::Recording)
    }

    async fn record_attempt(
        &self,
        request: ai::Request<'_>,
        prepared: ai::Prepared<'_>,
    ) -> Result<(), CallError> {
        self.current.record_attempt(request, prepared).await
    }

    fn finished_with_transport(&self, outcome: ai::Outcome<'_>, attempts: &[ai::Transport]) {
        match self.defect {
            Defect::Missing => self.current.finished(outcome),
            Defect::Duplicate => {
                let copy = ai::Outcome {
                    result: outcome.result.clone(),
                    ..outcome
                };
                self.current.finished_with_transport(copy, attempts);
                self.current.finished_with_transport(outcome, attempts);
            }
            Defect::StaleRecorder => self
                .previous
                .as_ref()
                .unwrap()
                .finished_with_transport(outcome, attempts),
            Defect::WrongCall => self.current.finished_with_transport(
                ai::Outcome {
                    call_id: "other",
                    ..outcome
                },
                attempts,
            ),
        }
    }
}

async fn misroute(host: &mut Host, door: &mut Gate<Audit>, defect: Defect) {
    let mut wiring = Wiring {
        gate: door,
        defect,
        previous: None,
    };
    if defect == Defect::StaleRecorder {
        // 预检在旧绑定后中止。下一次实际发送的通知包含正确调用号，却到达旧槽。
        let mut preflight = host.options();
        preflight.max_attempts = 0;
        assert_eq!(
            host.run("old", &mut wiring, preflight).await,
            Exit::Failed(Failure::Model(CallError::InvalidInput))
        );
        assert!(wiring.previous.is_some());
        assert_eq!(host.sent(), 0);
    }
    let exit = host.run("current", &mut wiring, host.options()).await;
    assert_eq!(exit, Exit::Failed(Failure::Model(CallError::Unavailable)));
    assert_eq!(host.sent(), 1);
}

#[test]
fn invalid_notice_fences_only_closure_and_never_replays_a_confirmed_send() {
    Worker::run(|worker| async move {
        for defect in [
            Defect::Missing,
            Defect::Duplicate,
            Defect::StaleRecorder,
            Defect::WrongCall,
        ] {
            let (mut host, writer) = Host::open();
            let mut door = gate(&worker, writer, None);
            misroute(&mut host, &mut door, defect).await;
            let retired = door.retire().await.unwrap();
            assert_eq!(retired.failure, None, "{defect:?}");
            assert_eq!(
                retired.journal.closure_error(),
                Some(match defect {
                    Defect::Missing | Defect::StaleRecorder => Error::MissingReport,
                    Defect::Duplicate | Defect::WrongCall => Error::Conflict,
                }),
                "{defect:?}"
            );
            assert!(retired.journal.fenced());
            let tip = retired.journal.revision().unwrap();
            assert_eq!(tip.number, 1);
            assert!(tip.prepared == retired.journal.confirmed());
            drop(retired.journal);

            let audit = retired.authority;
            assert_eq!(
                audit.binds,
                if defect == Defect::StaleRecorder {
                    2
                } else {
                    1
                }
            );
            assert!(audit.receipts == [tip.prepared]);
            let [(site, before, call)] = audit.intents.as_slice() else {
                panic!("expected one intent")
            };
            assert!(*before == host.floor.prepared);
            let history = host.read(tip);
            let snapshot = history.preparations().read(tip.prepared).unwrap();
            assert_eq!(snapshot.site(), site.id());
            assert_eq!(snapshot.input().call_id(), call);
            assert!(history.outcome(tip.prepared).unwrap().is_none());
            let resumed = host.resume(tip);
            assert!(!resumed.fenced());
            assert!(resumed.revision() == Some(tip));
            drop(resumed);
            assert!(host.read(tip).outcome(tip.prepared).unwrap().is_none());
            assert_eq!(host.sent(), 1);
        }
    })
    .unwrap();
}

#[test]
fn cancelled_waiter_retains_the_confirmation_and_prevents_reusing_the_sealed_site() {
    Worker::run(|worker| async move {
        let (mut host, writer) = Host::open();
        let (entered, confirmed) = oneshot::channel();
        let (release, pause) = mpsc::channel();
        let mut door = gate(&worker, writer, Some((entered, pause)));
        let options = host.options();
        let token = options.cancellation.clone();
        let interrupt = async {
            confirmed.await.unwrap();
            token.cancel();
        };
        let (exit, ()) = timeout(WAIT, async {
            tokio::join!(host.run("cancel", &mut door, options), interrupt)
        })
        .await
        .unwrap();
        assert_eq!(exit, Exit::Failed(Failure::Cancelled));
        assert_eq!(host.sent(), 0);

        // 独立确认已记下，回调仍未返回。放弃第一次交还等待不能取走写者。
        assert!(
            std::pin::pin!(door.retire())
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
                .is_pending()
        );
        release.send(()).unwrap();
        let retired = timeout(WAIT, door.retire()).await.unwrap().unwrap();
        assert!(door.retire().await.is_none());
        assert_eq!(retired.failure, Some(Fault::Interrupted));
        assert_eq!(retired.journal.closure_error(), None);
        assert!(!retired.journal.fenced());
        let tip = retired.journal.revision().unwrap();
        assert_eq!(tip.number, 2);
        assert!(retired.authority.receipts == [tip.prepared]);
        drop(retired.journal);

        let history = host.read(tip);
        let snapshot = history.preparations().read(tip.prepared).unwrap();
        assert_eq!(snapshot.site(), [1; 32]);
        let terminal = history.outcome(tip.prepared).unwrap().unwrap();
        assert!(terminal.revision() == tip);
        assert!(terminal.preparations() == [tip.prepared]);
        assert_eq!(terminal.attempts(), [ai::Transport::Unknown]);
        let outcome = terminal.outcome();
        assert_eq!(outcome.call_id, snapshot.input().call_id());
        assert_eq!(outcome.result, Err(CallError::Cancelled));

        // 即使换用全新 Site，宿主也无权直接复制准备。
        let mut resumed = host.resume(tip);
        assert_eq!(
            resumed.append([2; 32], snapshot.input()).err(),
            Some(Error::Mode)
        );
        assert!(resumed.revision() == Some(tip));
        drop(resumed);

        let mut fresh = gate(&worker, host.resume(tip), None);
        assert_eq!(
            host.run("reuse", &mut fresh, host.options()).await,
            Exit::Failed(Failure::Policy)
        );
        let refused = fresh.retire().await.unwrap();
        assert_eq!(refused.authority.binds, 1);
        assert!(refused.authority.intents.is_empty());
        assert_eq!(refused.journal.closure_error(), None);
        assert!(refused.journal.revision() == Some(tip));
        drop(refused.journal);
        let readback = host.read(tip);
        let original = readback.outcome(tip.prepared).unwrap().unwrap();
        assert_eq!(original.outcome().result, Err(CallError::Cancelled));
        assert_eq!(host.sent(), 0);
    })
    .unwrap();
}
