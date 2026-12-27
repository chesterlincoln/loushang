use async_trait::async_trait;
use loushang::harness::run_view::*;
use loushang::{
    agent::{Control, EntryPoint, Failure, Host, Limits, Phase, Sample, observe},
    ai::{
        Adapter, CallError, CallOptions, Cancellation, Catalog, Context, Event, Message, Output,
        Part, Reply, Request, Stop, ToolCall,
    },
    harness::{
        Action::{Assistant, Begin, Finish, Interrupt},
        Binding, Error, Session, SessionSnapshot,
    },
};
use serde_json::Value;
use std::{path::Path, sync::Arc};
use tokio::sync::Notify;

fn binding() -> Binding {
    Binding {
        session: "news".into(),
        product: "desk".into(),
        workspace: "town".into(),
        model: "local".into(),
    }
}
fn history(p: &Path) -> Result<SessionSnapshot, Error> {
    Session::inspect(p, &binding())?.ok_or(Error::Stale)
}
fn start(p: &Path, prompt: &str) -> (Session, Origin) {
    let mut s = Session::open(p, binding()).unwrap();
    s.apply(
        "request",
        Begin {
            prompt: prompt.into(),
        },
    )
    .unwrap();
    let key = Origin {
        source: "newsroom".into(),
        generation: 17,
        run: "sunday".into(),
        begin: history(p).unwrap().history_checkpoint(1).unwrap(),
    };
    (s, key)
}

fn reply(text: &str) -> loushang::harness::Action {
    Assistant {
        text: text.into(),
        calls: vec![],
    }
}

#[test]
fn one_run_can_have_more_than_one_reply() {
    let root = private_home();
    let read = || history(root.path());
    let (mut s, key) = start(root.path(), "report");
    let view = Watch::history(key);
    s.apply("summary", reply("brief")).unwrap();
    s.apply("details", reply("full")).unwrap();
    s.apply(
        "close",
        Finish {
            success: false,
            reason: "cancel".into(),
        },
    )
    .unwrap();
    s.apply(
        "other",
        Begin {
            prompt: "next".into(),
        },
    )
    .unwrap();
    s.apply("new", reply("another")).unwrap();
    let frame = view.capture(None, read).unwrap();
    assert_eq!(frame.latest_reply, Some(3));
    assert_eq!(
        frame.ending,
        Some(Ending::Finished {
            at: 4,
            success: false
        })
    );
    assert_eq!(frame.cursor.through().revision(), 6);
    assert_eq!(frame.cursor.origin().run, "sunday");
    assert_eq!(frame.cursor.event(), None);
    assert_eq!(
        view.capture(Some(&frame.cursor), read)
            .unwrap()
            .latest_reply,
        Some(3)
    );
}

#[test]
fn reject_a_different_run_or_rewritten_prefix() {
    let a = private_home();
    let b = private_home();
    let (mut first, key) = start(a.path(), "brief");
    let (mut other, _) = start(b.path(), "brief");
    let read = || history(a.path());
    let watch = Watch::history(key.clone());
    first.apply("answer", reply("17")).unwrap();
    other.apply("answer", reply("18")).unwrap();
    let f = watch.capture(None, read).unwrap();
    let old = Some(&f.cursor);
    assert!(matches!(
        watch.capture(old, || history(b.path())),
        Err(Error::Stale)
    ));
    for new in [
        Origin {
            source: "copy".into(),
            ..key.clone()
        },
        Origin {
            generation: 18,
            ..key.clone()
        },
        Origin {
            run: "monday".into(),
            ..key.clone()
        },
    ] {
        assert!(matches!(
            Watch::history(new).capture(old, || panic!()),
            Err(Error::Stale)
        ));
    }
    let wrong = Origin {
        begin: read().unwrap().history_checkpoint(2).unwrap(),
        ..key.clone()
    };
    assert!(matches!(
        Watch::history(wrong).capture(None, read),
        Err(Error::Stale)
    ));
    assert!(matches!(
        Watch::history(Origin {
            generation: 0,
            ..key
        })
        .capture(None, read),
        Err(Error::Invalid)
    ));
    assert!(matches!(
        watch.capture(old, || Err(Error::Denied)),
        Err(Error::Denied)
    ));
    assert_eq!(read().unwrap().revision(), 2);
}

#[derive(Default)]
struct Gates {
    ready: Notify,
    resume: Notify,
}
struct Bulletin(Arc<Gates>);
#[async_trait]
impl Adapter for Bulletin {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(serde_json::json!({}))
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        for _ in 0..2 {
            for _ in 0..90 {
                out.emit(Part::Text("x".into())).await?;
            }
            self.0.resume.notified().await;
        }
        out.emit(Part::End(Stop::Complete)).await
    }
}

struct Desk(Session, Arc<Gates>, u16);
#[async_trait]
impl Host for Desk {
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        let model = Catalog::builtin()
            .unwrap()
            .models()
            .find(|m| m.capabilities().stream && m.capabilities().tool_use)
            .unwrap()
            .clone();
        Ok(Sample {
            model,
            context: Context {
                messages: vec![Message::User("brief".into())],
                ..Context::default()
            },
            options: CallOptions::with_adapter(Bulletin(self.1.clone())),
        })
    }
    fn display(&mut self, e: Event) {
        if matches!(e, Event::Text(_)) {
            self.2 += 1;
            if self.2.is_multiple_of(90) {
                self.1.ready.notify_one();
            }
        }
    }
    async fn commit(&mut self, r: &Reply) -> Result<(), Failure> {
        self.0
            .apply("news", reply(&r.text))
            .map_err(|_| Failure::Storage)?;
        self.1.ready.notify_one();
        self.1.resume.notified().await;
        Ok(())
    }
    async fn execute(&mut self, _: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        panic!()
    }
}

#[tokio::test]
async fn two_gaps_and_a_reply_before_its_notification() {
    let root = private_home();
    let read = || history(root.path());
    let (s, key) = start(root.path(), "brief");
    let gates = Arc::new(Gates::default());
    let mut desk = Desk(s, gates.clone(), 0);
    let (drive, monitor) = observe(
        &mut desk,
        Limits::default(),
        Cancellation::new(),
        EntryPoint::Run,
    );
    let mut slow = monitor.clone();
    let watch = Watch::live(key.clone(), monitor);
    let f = watch.capture(None, read).unwrap();
    assert_eq!(slow.next().await.unwrap().sequence, 0);
    let view = async {
        let mut cursor = f.cursor;
        for _ in 0..2 {
            gates.ready.notified().await;
            let tick = slow.next().await.unwrap();
            assert!(tick.sequence > cursor.event().unwrap() + 1);
            let frame = watch.capture(Some(&cursor), read).unwrap();
            assert!(frame.jumped);
            assert_eq!(frame.driver.unwrap().phase, Phase::Preview);
            assert_eq!(frame.latest_reply, None);
            cursor = frame.cursor;
            assert!(!watch.capture(Some(&cursor), read).unwrap().jumped);
            gates.resume.notify_one();
        }
        gates.ready.notified().await;
        let written = watch.capture(Some(&cursor), read).unwrap();
        assert_eq!(written.latest_reply, Some(2));
        assert_eq!(written.driver.unwrap().phase, Phase::Preview);
        gates.resume.notify_one();
        written.cursor
    };
    let (report, prior) = tokio::join!(drive, view);
    assert_eq!(report.exit, loushang::agent::Exit::Complete);
    assert_eq!(desk.2, 180);
    assert_eq!(read().unwrap().revision(), 2);
    let tail = watch.capture(Some(&prior), read).unwrap();
    assert!(matches!(tail.driver.unwrap().phase, Phase::Finished(_)));
    assert_eq!(tail.ending, None);
    let offline = Watch::history(key)
        .capture(Some(&tail.cursor), read)
        .unwrap();
    assert!(offline.driver.is_none());
    assert_eq!(offline.latest_reply, Some(2));
}

#[test]
fn monitor_change_rejects_a_mixed_snapshot() {
    let root = private_home();
    let (s, key) = start(root.path(), "brief");
    let mut desk = Desk(s, Arc::default(), 0);
    let (drive, monitor) = observe(
        &mut desk,
        Limits::default(),
        Cancellation::new(),
        EntryPoint::Run,
    );
    let watch = Watch::live(key, monitor);
    let read = || history(root.path());
    let f = watch.capture(None, read).unwrap();
    assert!(matches!(
        watch.capture(Some(&f.cursor), || {
            let snapshot = read();
            drop(drive);
            snapshot
        }),
        Err(Error::Busy)
    ));
    let after = watch.capture(Some(&f.cursor), read).unwrap();
    assert_eq!(after.driver.unwrap().phase, Phase::Abandoned);
    assert_eq!(after.cursor.event(), Some(1));
    assert!(!after.jumped);
    assert_eq!(after.ending, None);
    assert_eq!(after.cursor.through().revision(), 1);
}

fn private_home() -> tempfile::TempDir {
    use std::os::unix::fs::PermissionsExt;
    let home = tempfile::tempdir().unwrap();
    std::fs::set_permissions(home.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    home
}

#[test]
fn interruption_belongs_to_the_original_run() {
    let root = private_home();
    let (mut s, key) = start(root.path(), "late");
    s.apply("interrupted", Interrupt).unwrap();
    s.apply(
        "new",
        Begin {
            prompt: "new".into(),
        },
    )
    .unwrap();
    s.apply("other", reply("unrelated")).unwrap();
    let frame = Watch::history(key)
        .capture(None, || history(root.path()))
        .unwrap();
    assert_eq!(frame.ending, Some(Ending::Interrupted { at: 2 }));
    assert_eq!(frame.latest_reply, None);
}

#[test]
fn tool_only_reply_and_failed_refresh_keep_the_same_source() {
    let root = private_home();
    let read = || history(root.path());
    let (mut session, key) = start(root.path(), "lookup");
    let watch = Watch::history(key);
    let empty = watch.capture(None, read).unwrap();
    session
        .apply(
            "ask",
            Assistant {
                text: String::new(),
                calls: vec!["look".into()],
            },
        )
        .unwrap();
    let prior = Some(&empty.cursor);
    assert!(matches!(
        watch.capture(prior, || Err(Error::Io)),
        Err(Error::Io)
    ));
    let view = watch.capture(prior, read).unwrap();
    assert_eq!(view.latest_reply, Some(2));
    assert_eq!(view.ending, None);
    assert_eq!(view.cursor.through().revision(), 2);
}

#[tokio::test]
async fn a_small_jump_can_still_be_in_the_reader_window() {
    let root = private_home();
    let read = || history(root.path());
    let (s, key) = start(root.path(), "brief");
    let mut desk = Desk(s, Arc::default(), 0);
    let (drive, mut reader) = observe(
        &mut desk,
        Limits { turns: 0, tools: 0 },
        Cancellation::new(),
        EntryPoint::Run,
    );
    let watch = Watch::live(key.clone(), reader.clone());
    let ready = watch.capture(None, read).unwrap();
    assert_eq!(reader.next().await.unwrap().sequence, 0);
    let _ = drive.await;
    let final_view = watch.capture(Some(&ready.cursor), read).unwrap();
    assert!(final_view.jumped);
    assert_eq!(reader.next().await.unwrap().sequence, 1);
    let offline = Watch::history(key)
        .capture(Some(&final_view.cursor), read)
        .unwrap();
    let restored = watch.capture(Some(&offline.cursor), read).unwrap();
    assert_eq!(restored.driver, final_view.driver);
    assert!(!restored.jumped);
    assert_eq!(restored.latest_reply, None);
}
