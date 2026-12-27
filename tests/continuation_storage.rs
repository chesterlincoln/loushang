use loushang::{
    agent::Failure,
    ai::{self, Cancellation, Tool, ToolCall},
    harness::{
        Action, Binding, Entry, Error, ForkPoint, Session, SessionDirectory,
        continuation::{Access, Admission, Head, Intent, Proof, commit, lookup},
        governance::*,
    },
    production::transcript::{Format, export},
};
use std::{
    cell::Cell,
    fs::{self, File},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
    time::Duration,
};

struct Fixture {
    host: tempfile::TempDir,
    root: File,
    intent: Intent,
    proof: Option<Proof>,
    inject: bool,
    revoke: bool,
    calls: Cell<usize>,
}
impl Access for Fixture {
    fn readable(&self) -> bool {
        !self.revoke || self.calls.get() < 2
    }
    fn confirm(&self, head: &Head, dir: &File) -> bool {
        let key = |file: &File| {
            let m = file.metadata().unwrap();
            (m.dev(), m.ino())
        };
        key(dir) == key(&self.root) && head.source == "home"
    }
    fn authorized(&self, intent: &Intent) -> bool {
        self.calls.set(self.calls.get() + 1);
        if self.inject && self.calls.get() == 2 {
            fs::write(self.path().join("s.inputs"), "unexpected").unwrap();
        }
        self.intent == *intent
    }
    fn receipt(&self, _: &str) -> Option<&Proof> {
        self.proof.as_ref()
    }
}
fn model() -> ai::Model {
    ai::Catalog::from_json(include_str!("../data/lab.json"))
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}
fn binding() -> Binding {
    Binding {
        session: "s".into(),
        product: "notes".into(),
        workspace: "west".into(),
        model: model().id().to_string(),
    }
}

impl Fixture {
    fn start() -> Self {
        let host = tempfile::Builder::new()
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir()
            .unwrap();
        let root = File::open(host.path()).unwrap();
        let dir = SessionDirectory::scan(host.path()).unwrap();
        drop(dir.create_first(&binding(), "original", "initial").unwrap());
        let dir = SessionDirectory::scan(host.path()).unwrap();
        drop(
            dir.prepare_resume(&dir.summary("s").unwrap())
                .unwrap()
                .resume()
                .unwrap(),
        );
        let view = Session::inspect(host.path(), &binding()).unwrap().unwrap();
        let base = Head {
            source: "home".into(),
            binding: binding(),
            history: view.history_checkpoint(2).unwrap(),
            writer: 5,
            inputs: None,
        };
        Self {
            host,
            root,
            intent: Intent {
                base,
                id: "again".into(),
                next: 6,
                choice: "secret-ref".into(),
                text: "private-text".into(),
            },
            proof: None,
            inject: false,
            revoke: false,
            calls: Cell::new(0),
        }
    }
    fn path(&self) -> &Path {
        self.host.path()
    }
    fn save(&mut self) {
        let Admission::New(live) = commit(self.path(), self, &self.intent).unwrap() else {
            panic!()
        };
        self.proof = Some(live.proof().clone());
    }
    fn log(&self) -> Vec<u8> {
        fs::read(self.path().join("s.json")).unwrap()
    }
    fn dir(&self) -> SessionDirectory {
        SessionDirectory::scan(self.path()).unwrap()
    }
    fn resume(&self) -> Session {
        let dir = self.dir();
        dir.prepare_resume(&dir.summary("s").unwrap())
            .unwrap()
            .resume()
            .unwrap()
    }
}

#[test]
fn queue_appearing_during_final_authorization_aborts_publication() {
    let mut site = Fixture::start();
    let before = site.log();
    site.inject = true;
    assert_eq!(
        commit(site.path(), &site, &site.intent).err(),
        Some(Error::Stale)
    );
    assert_eq!(site.log(), before);
    assert_eq!(
        fs::read(site.path().join("s.inputs")).unwrap(),
        b"unexpected"
    );
}

#[test]
fn unexpected_queue_blocks_readback_without_creation_evidence() {
    let mut site = Fixture::start();
    site.save();
    let original = site.log();
    fs::write(site.path().join("s.inputs"), "unexpected").unwrap();
    assert_eq!(lookup(site.path(), &site, "again"), Err(Error::Stale));
    let dir = site.dir();
    let selected = dir.prepare_resume(&dir.summary("s").unwrap()).unwrap();
    assert_eq!(selected.resume().err(), Some(Error::Stale));
    assert_eq!(site.log(), original);
}

#[test]
fn legacy_lookalike_cannot_substitute_for_a_governed_record() {
    let mut site = Fixture::start();
    let base = site.log();
    let mut old = site.resume();
    old.apply(
        "resume/1/again/5/6/secret-ref",
        Action::Begin {
            prompt: site.intent.text.clone(),
        },
    )
    .unwrap();
    drop(old);
    let old = Session::inspect(site.path(), &binding()).unwrap().unwrap();
    site.proof = Some(Proof {
        intent: site.intent.clone(),
        history: old.history_checkpoint(3).unwrap(),
    });
    assert_eq!(lookup(site.path(), &site, "again"), Err(Error::Conflict));
    let mut genuine = Fixture::start();
    fs::write(genuine.path().join("s.json"), base).unwrap();
    genuine.intent.base.history = site.intent.base.history.clone();
    genuine.save();
    let checked = Session::inspect(genuine.path(), &binding())
        .unwrap()
        .unwrap();
    assert_eq!(checked.since(0), old.since(0));
    let proof = genuine.proof.unwrap();
    assert_eq!(old.since_checkpoint(&proof.history), Err(Error::Stale));
    assert!(old.since_checkpoint(&proof.intent.base.history).is_ok());
}

#[test]
fn first_upgrade_is_sticky_and_not_disclosed_by_export() {
    let mut site = Fixture::start();
    site.save();
    let before = site.log();
    let file: serde_json::Value = serde_json::from_slice(&before).unwrap();
    assert_eq!(file["format"], 9);
    assert_eq!(file["managed_from"], 3);
    assert_eq!(
        Session::open(site.path(), binding()).err(),
        Some(Error::Version)
    );
    assert_eq!(site.log(), before);
    let mut writer = site.resume();
    let key = "resume/1/copy/6/7/forged";
    assert_eq!(
        writer.apply(
            key,
            Action::Begin {
                prompt: "copy".into()
            }
        ),
        Err(Error::Denied)
    );
    assert_eq!(writer.rename(key, 4, "copy"), Err(Error::Denied));
    writer.rename("title", 4, "title").unwrap();
    drop(writer);
    assert_eq!(lookup(site.path(), &site, "again"), Ok(3));
    let view = Session::inspect(site.path(), &binding()).unwrap().unwrap();
    for format in [Format::Html, Format::JsonLines] {
        let rendered = export(&view, format).unwrap();
        for secret in ["secret-ref", "private-text", "resume/1/"] {
            assert!(!rendered.contains(secret))
        }
    }
}

// Any call into the legacy product, user interface or adapter fails this test.
struct Blocked;
#[async_trait::async_trait]
impl Product for Blocked {
    fn instructions(&self) -> String {
        panic!()
    }
    fn revision(&self) -> String {
        panic!()
    }
    fn tools(&self) -> Vec<Tool> {
        panic!()
    }
    fn inspect(&self, _: &ToolCall) -> Request {
        panic!()
    }
    async fn perform(
        &mut self,
        _: &ToolCall,
        _: &str,
        _: &Cancellation,
    ) -> Result<Outcome, Failure> {
        panic!()
    }
}
#[async_trait::async_trait]
impl Interaction for Blocked {
    fn verify(&self) -> Result<(), Failure> {
        panic!()
    }
    fn committed(&mut self, _: &Entry) {
        panic!()
    }
    fn text(&mut self, _: &str) {
        panic!()
    }
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        panic!()
    }
}

async fn blocked(mut session: Session) {
    let before = session.since(0).unwrap().len();
    let mut run = Run {
        session: &mut session,
        product: &mut Blocked,
        ui: &mut Blocked,
        approval_timeout: Duration::from_secs(15),
    };
    assert!(matches!(
        run.start("fresh", "run", Turn::new(model())).await,
        Err(Failure::Policy)
    ));
    assert_eq!(session.since(0).unwrap().len(), before);
}

#[tokio::test]
async fn old_driver_cannot_run_against_local_or_copied_managed_history() {
    let mut site = Fixture::start();
    site.save();
    blocked(site.resume()).await;
    let dir = site.dir();
    let item = dir.summary("s").unwrap();
    drop(dir.fork(&item, ForkPoint::At(3), "branch").unwrap());
    let dir = site.dir();
    let child = dir.prepare_resume(&dir.summary("branch").unwrap()).unwrap();
    assert_eq!(child.snapshot().ancestry()[0].entries().len(), 3);
    blocked(child.resume().unwrap()).await;
    drop(
        dir.fork(&dir.summary("s").unwrap(), ForkPoint::Before(3), "earlier")
            .unwrap(),
    );
    let earlier = fs::read(site.path().join("earlier.json")).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&earlier).unwrap()["format"],
        4
    );
}

#[test]
fn a_stale_control_snapshot_cannot_reuse_a_committed_writer_generation() {
    let mut site = Fixture::start();
    site.save();
    let first = site.proof.take().unwrap();
    drop(site.resume());
    let current = Session::inspect(site.path(), &binding()).unwrap().unwrap();
    site.intent.base.history = current.history_checkpoint(4).unwrap();
    site.intent.id = "another".into();
    let before = site.log();
    assert_eq!(
        commit(site.path(), &site, &site.intent).err(),
        Some(Error::Stale)
    );
    assert_eq!(site.log(), before);
    site.intent.base.writer = 6;
    site.intent.next = 8;
    site.save();
    site.proof = Some(first);
    assert_eq!(lookup(site.path(), &site, "again"), Ok(3));
}

#[test]
fn revocation_after_final_admission_withholds_receipt_and_releases_writer() {
    let mut site = Fixture::start();
    site.revoke = true;
    assert_eq!(
        commit(site.path(), &site, &site.intent).err(),
        Some(Error::Denied)
    );
    site.revoke = false;
    let view = Session::inspect(site.path(), &binding()).unwrap().unwrap();
    assert_eq!(view.revision(), 3);
    assert_eq!(lookup(site.path(), &site, "again"), Err(Error::Stale));
    assert_eq!(
        commit(site.path(), &site, &site.intent).err(),
        Some(Error::Stale)
    );
    assert_eq!(site.resume().since(3).unwrap()[0].action, Action::Interrupt);
}

#[test]
fn downgrade_does_not_grant_the_old_driver_a_writer() {
    let mut site = Fixture::start();
    site.save();
    let mut body: serde_json::Value = serde_json::from_slice(&site.log()).unwrap();
    body["format"] = 4.into();
    let bytes = serde_json::to_vec(&body).unwrap();
    fs::write(site.path().join("s.json"), &bytes).unwrap();
    assert_eq!(
        Session::open(site.path(), binding()).err(),
        Some(Error::Corrupt)
    );
    assert_eq!(site.log(), bytes);
}

fn legacy_action() -> Action {
    Action::Begin {
        prompt: "original legacy question".into(),
    }
}

fn verify_local_retry(writer: &mut Session) {
    let same = writer.apply("resume/legacy", legacy_action());
    let changed = writer.apply(
        "resume/legacy",
        Action::Begin {
            prompt: "changed".into(),
        },
    );
    assert_eq!(
        (same.as_ref().map(|r| r.sequence), changed),
        (Ok(3), Err(Error::Conflict))
    );
    let receipt = same.unwrap();
    assert!(!receipt.fresh);
    assert!(!receipt.permits_execution());
}

#[test]
fn upgrade_preserves_only_the_local_legacy_receipt() {
    let mut site = Fixture::start();
    let mut old = site.resume();
    assert!(old.apply("resume/legacy", legacy_action()).unwrap().fresh);
    old.recover().unwrap();
    verify_local_retry(&mut old);
    drop(old);
    let snapshot = Session::inspect(site.path(), &binding()).unwrap().unwrap();
    site.intent.base.history = snapshot.history_checkpoint(4).unwrap();
    site.save();
    let mut writer = site.resume();
    let stable = site.log();
    verify_local_retry(&mut writer);
    let governed = writer.since(4).unwrap()[0].clone();
    assert_eq!(
        writer.apply(&governed.op, governed.action),
        Err(Error::Denied)
    );
    assert_eq!(
        writer.apply("resume/new", legacy_action()),
        Err(Error::Denied)
    );
    assert!(writer.since(6).unwrap().is_empty());
    drop(writer);
    assert_eq!(site.log(), stable);
    assert_eq!(lookup(site.path(), &site, "again"), Ok(5));

    let dir = site.dir();
    let mut child = dir
        .fork(&dir.summary("s").unwrap(), ForkPoint::Tip, "child")
        .unwrap();
    assert_eq!(child.ancestry()[0].entries()[2].op, "resume/legacy");
    assert_eq!(
        child.apply("resume/legacy", legacy_action()),
        Err(Error::Denied)
    );
    assert!(child.since(0).unwrap().is_empty());

    let mut stale = site.resume();
    fs::rename(site.path().join("s.json"), site.path().join("saved")).unwrap();
    assert_eq!(
        stale.apply("resume/legacy", legacy_action()),
        Err(Error::Io)
    );
}

#[test]
fn a_missing_queue_cannot_hide_a_later_input_reference() {
    use loushang::harness::inputs::{Change, Lane, Request};
    let mut site = Fixture::start();
    site.save();
    // Simulate a later host enabling a queue without proof in this old receipt.
    let empty = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let mark = SessionDirectory::scan(empty.path())
        .unwrap()
        .create(binding())
        .unwrap()
        .create_inputs()
        .unwrap()
        .checkpoint();
    let queue = site.path().join("s.inputs");
    fs::copy(empty.path().join("s.inputs"), &queue).unwrap();
    let dir = site.dir();
    let mut writer = dir
        .prepare_resume(&dir.summary("s").unwrap())
        .unwrap()
        .resume_at_inputs(&mark)
        .unwrap();
    writer.apply("later", legacy_action()).unwrap();
    let req = Request {
        id: "note".into(),
        operator: "operator".into(),
        change: Change::Submit {
            lane: Lane::FollowUp,
            text: "one".into(),
            configuration: "default".into(),
        },
    };
    let base = writer.inputs().unwrap();
    writer.change_inputs(&base, req.clone()).unwrap();
    writer
        .apply(
            "reply",
            Action::Assistant {
                text: "ok".into(),
                calls: Vec::new(),
            },
        )
        .unwrap();
    let ready = writer.inputs().unwrap();
    let position = writer.commit_input(&ready, &req).unwrap();
    let confirmed = writer.inputs().unwrap().checkpoint();
    drop(writer);
    let original = site.log();
    let parked = site.path().join("saved");
    fs::rename(&queue, &parked).unwrap();
    assert_eq!(lookup(site.path(), &site, "again"), Err(Error::Stale));
    assert_eq!(
        commit(site.path(), &site, &site.intent).err(),
        Some(Error::Stale)
    );
    assert_eq!(site.log(), original);
    assert!(!queue.exists());

    // Restoring the queue does not change the original no-queue receipt.
    fs::rename(&parked, &queue).unwrap();
    assert_eq!(lookup(site.path(), &site, "again"), Err(Error::Stale));
    let dir = site.dir();
    let mut restored = dir
        .prepare_resume(&dir.summary("s").unwrap())
        .unwrap()
        .resume_at_inputs(&confirmed)
        .unwrap();
    let checked = restored.inputs().unwrap();
    let mut committed = checked.committed();
    let (at, record) = committed.next().unwrap();
    assert_eq!(position, at);
    assert!(record.request == req);
    assert!(committed.next().is_none());
}
