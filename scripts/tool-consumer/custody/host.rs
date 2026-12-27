//! Fixed trusted consumer for tests and example. No remote effects.
use loushang::{
    agent::Failure,
    ai::{Cancellation, Tool, ToolCall},
    harness::{
        Action, Binding, Disposition, Entry, Session, SessionDirectory,
        continuation::Head,
        custody::{Admission, Job, Proposal, Recorder, Site},
        governance::{
            Interaction, Outcome, Product, Request, Run,
            approval::{Answer, Impact, Review, Right},
            call_key,
            control::{self, Controller, ExecutionGate, Scope, Ticket},
        },
    },
};
use serde_json::json;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::{
    fs::{self, File},
    path::Path,
    sync::Mutex,
    time::Duration,
};

pub struct Host {
    pub site: Site,
    pub proposal: Proposal,
    pub gate: ExecutionGate,
    pub writer: Session,
    pub ui: Desk,
    pub call: ToolCall,
}

pub struct Desk {
    issuer: Mutex<Controller>,
    ticket: Ticket,
    pub takeover: bool,
    pub approve: bool,
    // Independent one-shot test signals. Only cancel reaches Run.
    pub reviewed: Cancellation,
    pub notified: Cancellation,
    pub cancel: Cancellation,
    pub after: Option<Box<dyn Fn() + Send + Sync>>,
}

#[async_trait::async_trait]
impl Interaction for Desk {
    fn verify(&self) -> Result<(), Failure> {
        let scope = self
            .issuer
            .lock()
            .map_err(|_| Failure::Policy)?
            .query(1, &self.ticket)?;
        (scope == Scope::Execute)
            .then_some(())
            .ok_or(Failure::Policy)
    }
    fn text(&mut self, _: &str) {}
    fn committed(&mut self, entry: &Entry) {
        if matches!(entry.action, Action::Decide { approve: true, .. }) {
            self.notified.cancel();
            if let Some(stop) = &self.after {
                stop()
            }
            if self.takeover
                && let Ok(mut issuer) = self.issuer.lock()
            {
                let _ = issuer.takeover(&self.ticket, 2, Scope::Execute);
            }
        }
    }
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        None
    }
    fn permits_review(&self, _: Right) -> bool {
        self.verify().is_ok()
    }
    async fn review(&mut self, review: Review<'_>) -> Option<Answer> {
        if !self.approve {
            return Some(review.refuse());
        }
        if let Some(details) = review.details() {
            // Fixed test answer. Policy must already have compared the full disclosure.
            self.reviewed.cancel();
            return Some(details.approve());
        }
        Some(review.open())
    }
}

#[derive(Default)]
pub struct ProductPort<'a> {
    pub change: Option<&'a (dyn Fn(&mut Impact) + Sync)>,
    pub version: Option<&'a str>,
    pub worker: Option<&'a (dyn Fn() -> Result<(), Failure> + Sync)>,
    pub deliveries: usize,
}

#[async_trait::async_trait]
impl Product for ProductPort<'_> {
    fn instructions(&self) -> String {
        "归档".into()
    }
    fn tools(&self) -> Vec<Tool> {
        vec![Tool {
            name: "archive".into(),
            description: self.instructions(),
            parameters: json!({"type":"object"}),
        }]
    }
    fn revision(&self) -> String {
        "one".into()
    }
    fn inspect(&self, _: &ToolCall) -> Request {
        Request::Approval {
            summary: self.instructions(),
            version: self
                .version
                .map(str::to_owned)
                .unwrap_or_else(|| self.revision()),
        }
    }
    fn impact(&self, _: &ToolCall, _: &str) -> Result<Option<Impact>, Failure> {
        let mut impact = Impact {
            action: self.instructions(),
            target: "box-7".into(),
            parameters: "第七项".into(),
            permissions: "写入".into(),
            consequences: "新副本".into(),
        };
        if let Some(change) = self.change {
            change(&mut impact);
        }
        Ok(Some(impact))
    }
    async fn perform(
        &mut self,
        _: &ToolCall,
        _: &str,
        _: &Cancellation,
    ) -> Result<Outcome, Failure> {
        self.deliveries += 1;
        self.worker.ok_or(Failure::Unresolved)?()?;
        Ok(Outcome {
            content: "已归档".into(),
            failed: false,
        })
    }
}

pub fn complete(worker: &Recorder<'_>) -> Result<(), Failure> {
    worker.started().map_err(|_| Failure::Unresolved)?;
    worker
        .finished(Disposition::Succeeded)
        .map_err(|_| Failure::Unresolved)?;
    worker.cleaned().map_err(|_| Failure::Unresolved)
}

pub fn site(root: &Path) -> Site {
    Site {
        registry: root.join("registry"),
        project: root.join("project"),
        sessions: root.join("sessions"),
        depot: root.join("depot"),
        owner: root.join("owner"),
    }
}
fn setup(root: &Path) -> Option<Site> {
    let site = site(root);
    for dir in [&site.registry, &site.project, &site.sessions, &site.depot] {
        fs::DirBuilder::new().mode(0o700).create(dir).ok()?;
    }
    File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&site.owner)
        .ok()?;
    Some(site)
}

fn prepare(site: &Site, queued: bool) -> Option<(Session, Job, ToolCall)> {
    let binding = Binding {
        session: "session".into(),
        model: "offline".into(),
        workspace: "local".into(),
        product: "files".into(),
    };
    let mut writer = SessionDirectory::scan(&site.sessions)
        .ok()?
        .create(binding.clone())
        .ok()?;
    let inputs = if queued {
        Some(writer.create_inputs().ok()?.checkpoint())
    } else {
        None
    };
    let call = ToolCall {
        id: "one".into(),
        name: "archive".into(),
        arguments: json!({}),
    };
    let key = call_key(&ProductPort::default(), &call)?;
    writer
        .apply(
            "begin",
            Action::Begin {
                prompt: "归档".into(),
            },
        )
        .ok()?;
    writer
        .apply(
            "request",
            Action::Assistant {
                text: String::new(),
                calls: vec![key.clone()],
            },
        )
        .ok()?;
    let order = request(site, binding, inputs, key)?;
    Some((writer, order, call))
}
fn request(
    site: &Site,
    binding: Binding,
    inputs: Option<loushang::harness::inputs::Checkpoint>,
    key: String,
) -> Option<Job> {
    let history = Session::inspect(&site.sessions, &binding)
        .ok()??
        .history_checkpoint(2)
        .ok()?;
    let base = Head {
        source: "desk".into(),
        writer: 9,
        binding,
        history,
        inputs,
    };
    Some(Job {
        base,
        id: "request7".into(),
        executor: "archive".into(),
        plan: "plan-7".into(),
        call: key,
    })
}

impl Host {
    pub fn new(root: &Path) -> Option<Self> {
        Self::with_queue(root, true)
    }
    pub fn with_queue(root: &Path, queued: bool) -> Option<Self> {
        let site = setup(root)?;
        let (writer, job, call) = prepare(&site, queued)?;
        // Host registration for this fixed job, independent of the live Product.
        let proposal = Proposal {
            job,
            summary: "归档".into(),
            version: "one".into(),
            impact: Impact {
                action: "归档".into(),
                target: "box-7".into(),
                parameters: "第七项".into(),
                permissions: "写入".into(),
                consequences: "新副本".into(),
            },
        };
        let (mut issuer, mut gate) = control::bind(|| true);
        let ticket = issuer.grant(1, Scope::Execute).ok()?;
        gate.begin(1, &ticket, 1, &Cancellation::new()).ok()?;
        let ui = Desk {
            issuer: Mutex::new(issuer),
            ticket,
            takeover: false,
            approve: true,
            reviewed: Cancellation::new(),
            notified: Cancellation::new(),
            cancel: Cancellation::new(),
            after: None,
        };
        Some(Self {
            site,
            proposal,
            gate,
            writer,
            ui,
            call,
        })
    }

    pub fn owner(&self) -> Option<File> {
        File::open(&self.site.owner).ok()
    }
}

pub async fn run(
    admission: Admission<'_>,
    writer: &mut Session,
    ui: &mut Desk,
    call: &ToolCall,
    product: &mut ProductPort<'_>,
) -> Result<Outcome, Failure> {
    let cancel = ui.cancel.clone();
    let mut run = Run {
        session: writer,
        product,
        ui,
        approval_timeout: Duration::from_secs(5),
    };
    admission.handle(&mut run, call, &cancel).await
}
