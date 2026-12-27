//! 仅写者进程装配模型。独立回执位于双根以外，追加后逐份同步。
use super::*;
use loushang::{
    agent::Exit,
    ai::{CallError, Part},
    harness::{
        Binding,
        governance::Sampling,
        model_input::gate::{Authority, Evidence, Gate, Purpose, Refusal, Site, Source, Worker},
    },
};
use search::{ASSEMBLY, Trip};
use std::{
    io::Write,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
};

fn save(name: &str, value: impl serde::Serialize) {
    let mut file = File::create_new(Path::new("custody").join(name)).unwrap();
    file.write_all(&serde_json::to_vec(&value).unwrap())
        .unwrap();
    file.sync_all().unwrap();
    File::open("custody").unwrap().sync_all().unwrap();
}

fn save_revision(name: &str, at: Revision) {
    save(
        name,
        (at.number, at.seal, at.prepared.count, at.prepared.seal),
    );
}

struct Audit {
    source: Source,
    model: ai::Model,
    binding: Binding,
}

impl Authority for Audit {
    fn source(&self) -> &Source {
        &self.source
    }

    fn observe(&self, _: &Sampling<'_>) -> Result<Evidence, Refusal> {
        Ok(Evidence {
            purpose: Purpose::Main,
            assembly: ASSEMBLY,
            registration: ASSEMBLY.mount,
        })
    }

    fn bind(&mut self, sample: Sampling<'_>, _: Evidence) -> Result<Site, Refusal> {
        assert!(sample.model == &self.model);
        assert_eq!(sample.binding, &self.binding);
        assert_eq!((sample.begin, sample.head, sample.round), (1, 1, 1));
        assert_eq!(sample.product_revision, "v1");
        Site::new(SITE)
    }

    fn intent(
        &mut self,
        site: Site,
        before: Checkpoint,
        input: &Projection,
    ) -> Result<(), Refusal> {
        save(
            &format!("intent-{}", input.attempt()),
            intent(site.id(), before, input),
        );
        Ok(())
    }

    fn confirm(&mut self, site: Site, at: Checkpoint, input: &Projection) -> Result<(), Refusal> {
        assert_eq!(site.id(), SITE);
        save(&format!("confirm-{}", input.attempt()), (at.count, at.seal));
        Ok(())
    }
}

struct Local(Arc<AtomicUsize>);

#[async_trait::async_trait]
impl ai::Adapter for Local {
    fn prepare(&self, _: ai::Request<'_>) -> Result<Value, CallError> {
        Ok(json!({"query":"高铁"}))
    }

    async fn send(&self, _: &Value, output: &ai::Output) -> Result<(), CallError> {
        let index = self.0.fetch_add(1, Ordering::SeqCst);
        if index < 2 {
            output.report_transport(Transport::HttpStatus([503, 502][index]));
            return Err(CallError::Unavailable);
        }
        output.report_transport(Transport::Response);
        output.emit(Part::Text("高铁".into())).await?;
        output.emit(Part::Usage(usage())).await?;
        output.emit(Part::End(Stop::Complete)).await
    }
}

fn signal(stage: &str, sends: &AtomicUsize) {
    save("sends", sends.load(Ordering::SeqCst));
    println!("\nHR25 {stage}");
    std::io::stdout().flush().unwrap();
    if stage != SAVED {
        // 父进程验证独占后强制终止。此处定时仅防失联，不用于推断进度。
        let (_hold, wait) = mpsc::channel::<()>();
        let _ = wait.recv_timeout(2 * WAIT);
        panic!("未在指定窗口终止");
    }
}

pub fn run(window: &str) {
    Worker::run(|worker| async move {
        let here = Path::new(".");
        let [data, control] = roots(here);
        let writer = Journal::create_tracked(SOURCE, &data, &control).unwrap();
        save("origin", origin(here));
        save_revision("floor", writer.revision().unwrap());
        let mut trip = Trip::open(Path::new("session"));
        let (source, permission) = Source::pair(ASSEMBLY);
        let audit = Audit {
            source,
            model: trip.model.clone(),
            binding: trip.session.binding().clone(),
        };
        let mut gate = Gate::new(&worker, permission.lease().unwrap(), writer, audit);
        let sends = Arc::<AtomicUsize>::default();
        let mut options = ai::CallOptions::with_adapter(Local(sends.clone()));
        options.max_attempts = 3;
        assert_eq!(trip.run("lookup", &mut gate, options).await, Exit::Complete);
        if window == PREPARED {
            signal(PREPARED, &sends);
        }
        let retired = gate.retire().await.unwrap();
        assert_eq!(retired.failure, None);
        assert_eq!(retired.journal.closure_error(), None);
        let tip = retired.journal.revision().unwrap();
        assert_eq!(tip.number, 4);
        assert_eq!(tip.prepared, retired.journal.confirmed());
        if window == SEALED {
            signal(SEALED, &sends);
        }
        save_revision("tip", tip);
        signal(SAVED, &sends);
    })
    .unwrap();
}
