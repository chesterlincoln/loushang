mod closing;
use super::*;
use crate::harness::{Action, Binding, Entry, ReplyAnchor, Session, governance::new_operation};
use std::{
    collections::BTreeSet,
    fs::{File, Permissions},
    os::unix::fs::PermissionsExt,
    sync::atomic::{AtomicU16, Ordering::Relaxed},
};

const LIMIT: u16 = 4096;
const ASSEMBLY: Assembly = Assembly {
    profile: [1; 32],
    mount_profile: [2; 32],
    mount: Mount {
        graph: [3; 32],
        runtime: [4; 32],
        generation: 1,
    },
};

#[derive(Default)]
struct Calls {
    source: AtomicU16,
    observe: AtomicU16,
    bind: AtomicU16,
    track: AtomicU16,
}

impl Calls {
    fn check(&self, expected: u16) {
        assert_eq!(self.source.load(Relaxed), expected, "source");
        assert_eq!(self.observe.load(Relaxed), expected, "observe");
        assert_eq!(self.bind.load(Relaxed), expected, "bind");
        assert_eq!(self.track.load(Relaxed), expected, "track");
    }
}

struct Counter {
    source: Source,
    calls: Arc<Calls>,
    sites: BTreeSet<[u8; 32]>,
    repeat_first: bool,
    intents: u16,
}

impl Authority for Counter {
    fn source(&self) -> &Source {
        self.calls.source.fetch_add(1, Relaxed);
        &self.source
    }
    fn observe(&self, _: &Sampling<'_>) -> Result<Evidence, Refusal> {
        self.calls.observe.fetch_add(1, Relaxed);
        Ok(Evidence {
            purpose: Purpose::Main,
            assembly: ASSEMBLY,
            registration: ASSEMBLY.mount,
        })
    }
    fn bind(&mut self, _: Sampling<'_>, _: Evidence) -> Result<Site, Refusal> {
        let id_number = self.calls.bind.fetch_add(1, Relaxed) + 1;
        let id_number = if self.repeat_first { 1 } else { id_number };
        let mut id = [0; 32];
        id[..2].copy_from_slice(&id_number.to_be_bytes());
        Site::new(id)
    }
    fn track(&mut self, report: CallReport) -> Result<(), Refusal> {
        self.calls.track.fetch_add(1, Relaxed);
        assert!(self.sites.insert(report.site().id()));
        assert!(matches!(report.read(), Observation::Missing));
        Ok(())
    }
    fn intent(&mut self, _: Site, _: Checkpoint, _: &Projection) -> Result<(), Refusal> {
        self.intents += 1;
        Ok(())
    }
    fn confirm(&mut self, _: Site, _: Checkpoint, _: &Projection) -> Result<(), Refusal> {
        Ok(())
    }
}

fn task(model: &ai::Model) -> Session {
    let binding = Binding {
        session: "travel".into(),
        product: "search".into(),
        workspace: "tickets".into(),
        model: model.id().to_string(),
    };
    let begin = Entry {
        sequence: 1,
        op: "user/search".into(),
        action: Action::Begin {
            prompt: "高铁票".into(),
        },
    };
    Session::replay(binding, vec![begin]).unwrap()
}

struct Task {
    roots: [tempfile::TempDir; 2],
    model: ai::Model,
    session: Session,
}

impl Task {
    fn new() -> Self {
        let roots = std::array::from_fn(|_| {
            tempfile::Builder::new()
                .permissions(Permissions::from_mode(0o700))
                .tempdir()
                .unwrap()
        });
        let catalog = ai::Catalog::from_json(include_str!("../../../../data/lab.json")).unwrap();
        let model = catalog.resolve("lab/writer").unwrap().clone();
        Self {
            roots,
            session: task(&model),
            model,
        }
    }

    fn files(&self) -> [File; 2] {
        self.roots
            .each_ref()
            .map(|dir| File::open(dir.path()).unwrap())
    }

    fn writer(&self) -> Journal {
        let [data, control] = self.files();
        Journal::create_tracked([5; 32], &data, &control).unwrap()
    }

    fn sample(&self) -> Sampling<'_> {
        Sampling {
            reply_anchor: ReplyAnchor::reserve(&self.session, new_operation().unwrap()).unwrap(),
            binding: self.session.binding(),
            begin: 1,
            head: 1,
            round: 1,
            product_revision: "v1",
            model: &self.model,
        }
    }

    async fn prepare(&self, ticket: &dyn Recorder, call: &str) -> Result<(), CallError> {
        ticket
            .record_attempt(
                ai::Request {
                    model: &self.model,
                    context: &ai::Context::user("高铁票"),
                    generation: &ai::Generation::default(),
                    streaming: false,
                    schema: None,
                },
                ai::Prepared {
                    model: self.model.id(),
                    call_id: call,
                    attempt: 1,
                    body: &serde_json::Value::Null,
                },
            )
            .await
    }
}

fn gate(
    worker: &Worker,
    writer: Journal,
    repeat_first: bool,
) -> (Gate<Counter>, Permission, Arc<Calls>) {
    let (source, permission) = Source::pair(ASSEMBLY);
    let calls = Arc::new(Calls::default());
    let counter = Counter {
        source,
        calls: calls.clone(),
        sites: BTreeSet::new(),
        repeat_first,
        intents: 0,
    };
    (
        Gate::new(worker, permission.lease().unwrap(), writer, counter),
        permission,
        calls,
    )
}

// 只压测登记边界，不声称 Agent 会产生 4096 轮调用。每次从同一任务前缀
// 重新保留回复位置，取得记录器就释放，不追加准备。
#[test]
fn empty_bindings_exhaust_capacity_before_authority_side_effects() {
    Worker::run(|worker| async move {
        let task = Task::new();
        let writer = task.writer();
        let floor = writer.revision().unwrap();
        let (mut gate, _, calls) = gate(&worker, writer, false);
        calls.check(0);
        for n in 1..=LIMIT {
            assert!(gate.bind(task.sample()).is_ok(), "第 {n} 次绑定被拒");
            calls.check(n);
        }
        assert_eq!(gate.bind(task.sample()).err(), Some(Failure::Policy));
        calls.check(LIMIT);

        let retired = gate.retire().await.unwrap();
        assert_eq!(retired.failure, Some(Fault::Bind(Refusal::Policy)));
        calls.check(LIMIT);
        assert_eq!(retired.authority.sites.len(), usize::from(LIMIT));
        assert_eq!(retired.journal.closure_error(), None);
        assert!(retired.journal.revision() == Some(floor));
    })
    .unwrap();
}

#[test]
fn legacy_gate_has_no_report_quota_or_closure_requirement() {
    Worker::run(|worker| async move {
        let task = Task::new();
        let [data, control] = task.files();
        let writer = Journal::create([5; 32], &data, &control).unwrap();
        let (mut gate, _, calls) = gate(&worker, writer, false);
        for _ in 0..LIMIT {
            gate.bind(task.sample()).unwrap();
        }
        let ticket = gate.bind(task.sample()).unwrap();
        calls.check(LIMIT + 1);
        task.prepare(&*ticket, "legacy").await.unwrap();
        let retired = gate.retire().await.unwrap();
        assert_eq!(retired.failure, None);
        assert_eq!(retired.journal.confirmed().count, 1);
        assert!(retired.journal.revision().is_none());
        assert_eq!(retired.journal.closure_error(), None);
        assert!(!retired.journal.fenced());
    })
    .unwrap();
}

#[test]
fn duplicate_empty_site_is_rejected_after_binding_but_before_tracking() {
    Worker::run(|worker| async move {
        let task = Task::new();
        let (mut gate, _, calls) = gate(&worker, task.writer(), true);
        gate.bind(task.sample()).unwrap();
        assert_eq!(gate.bind(task.sample()).err(), Some(Failure::Policy));
        let retired = gate.retire().await.unwrap();
        assert_eq!(retired.failure, Some(Fault::Bind(Refusal::Policy)));
        assert_eq!(calls.bind.load(Relaxed), 2);
        assert_eq!(calls.track.load(Relaxed), 1);
        assert_eq!(retired.authority.intents, 0);
        assert_eq!(retired.journal.revision().unwrap().number, 0);
    })
    .unwrap();
}

#[test]
fn old_unsealed_site_is_rejected_before_tracking_even_with_a_new_authority() {
    Worker::run(|worker| async move {
        let task = Task::new();
        let (mut first, _, _) = gate(&worker, task.writer(), false);
        let ticket = first.bind(task.sample()).unwrap();
        task.prepare(&*ticket, "first").await.unwrap();
        let writer = first.retire().await.unwrap().journal;
        assert_eq!(writer.closure_error(), Some(journal::Error::MissingReport));
        let tip = writer.revision().unwrap();
        drop(writer);
        let [data, control] = task.files();
        let writer = Journal::resume_tracked([5; 32], tip, &data, &control).unwrap();
        let (mut second, _, calls) = gate(&worker, writer, false);
        assert_eq!(second.bind(task.sample()).err(), Some(Failure::Policy));
        let retired = second.retire().await.unwrap();
        assert_eq!(retired.failure, Some(Fault::Bind(Refusal::Policy)));
        assert_eq!(calls.bind.load(Relaxed), 1);
        assert_eq!(calls.track.load(Relaxed), 0);
        assert_eq!(retired.authority.intents, 0);
        assert!(retired.journal.revision() == Some(tip));
        assert_eq!(retired.journal.closure_error(), None);
    })
    .unwrap();
}
