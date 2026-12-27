//! 独立的离线客户端。只给一个模型和一个无工具任务授权。
//! 意图与确认仅作内存对照，不能用于实际的崩溃恢复。
#[path = "search.rs"]
mod search;
use super::*;
use loushang::harness::model_input::{
    Projection,
    archive::Checkpoint,
    gate::{Authority, Evidence, Purpose, Refusal, Site, Source},
    journal::{History, Revision},
};
use search::{ASSEMBLY, Trip};
use serde_json::{Value, json};
use std::{
    fs::{File, Permissions},
    os::unix::fs::PermissionsExt,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
};
use tempfile::TempDir;
use tokio::sync::oneshot;

const SOURCE: [u8; 32] = [93; 32];
pub type Pause = (oneshot::Sender<()>, mpsc::Receiver<()>);

pub struct Audit {
    source: Source,
    pause: Option<Pause>,
    pub binds: u8,
    pub intents: Vec<(Site, Checkpoint, String)>,
    pub receipts: Vec<Checkpoint>,
}

pub fn gate(worker: &Worker, writer: Journal, pause: Option<Pause>) -> Gate<Audit> {
    let (source, permission) = Source::pair(ASSEMBLY);
    let audit = Audit {
        source,
        pause,
        binds: 0,
        intents: vec![],
        receipts: vec![],
    };
    Gate::new(worker, permission.lease().unwrap(), writer, audit)
}

// 保留默认 track，门须能独立收尾。每个新授权者故意从同一个 Site 起步。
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
    fn bind(&mut self, _: Sampling<'_>, _: Evidence) -> Result<Site, Refusal> {
        self.binds += 1;
        Site::new([self.binds; 32])
    }
    fn intent(
        &mut self,
        site: Site,
        before: Checkpoint,
        input: &Projection,
    ) -> Result<(), Refusal> {
        self.intents.push((site, before, input.call_id().into()));
        Ok(())
    }
    fn confirm(&mut self, _: Site, at: Checkpoint, _: &Projection) -> Result<(), Refusal> {
        self.receipts.push(at);
        if let Some((entered, release)) = self.pause.take() {
            entered.send(()).unwrap();
            release.recv_timeout(2 * WAIT).unwrap();
        }
        Ok(())
    }
}

#[derive(Clone, Default)]
struct Wire(Arc<AtomicUsize>);

#[async_trait::async_trait]
impl ai::Adapter for Wire {
    fn prepare(&self, _: ai::Request<'_>) -> Result<Value, CallError> {
        Ok(json!({"query":"高铁"}))
    }
    async fn send(&self, _: &Value, _: &ai::Output) -> Result<(), CallError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Err(CallError::Unavailable)
    }
}

fn private() -> TempDir {
    tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}

pub struct Host {
    trip: Trip,
    wire: Wire,
    data: File,
    control: File,
    pub floor: Revision,
    _roots: [TempDir; 3],
}

impl Host {
    pub fn open() -> (Self, Journal) {
        let roots = [private(), private(), private()];
        let data = File::open(roots[0].path()).unwrap();
        let control = File::open(roots[1].path()).unwrap();
        let writer = Journal::create_tracked(SOURCE, &data, &control).unwrap();
        let host = Self {
            trip: Trip::open(roots[2].path()),
            wire: Wire::default(),
            data,
            control,
            floor: writer.revision().unwrap(),
            _roots: roots,
        };
        (host, writer)
    }

    pub fn options(&self) -> ai::CallOptions {
        ai::CallOptions::with_adapter(self.wire.clone())
    }

    pub async fn run(
        &mut self,
        op: &str,
        recording: &mut dyn Recording,
        options: ai::CallOptions,
    ) -> Exit {
        self.trip.run(op, recording, options).await
    }

    pub fn sent(&self) -> usize {
        self.wire.0.load(Ordering::SeqCst)
    }

    pub fn read(&self, tip: Revision) -> History {
        let history =
            journal::inspect_tracked(SOURCE, self.floor, &self.data, &self.control).unwrap();
        assert!(history.observed() == tip);
        assert!(history.preparations().observed() == tip.prepared);
        history
    }

    pub fn resume(&self, tip: Revision) -> Journal {
        Journal::resume_tracked(SOURCE, tip, &self.data, &self.control).unwrap()
    }
}
