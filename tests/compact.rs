use loushang::harness::{
    Action, Binding, Error, Session, SessionDirectory, State,
    context::{
        Item,
        compaction::{Cause, Fault, Job, prepare, reopen},
        reduction::{Batch, Cancellation, Coordinator, Failure, Reducer},
    },
    inputs::{Change, Lane, Request, Status},
};
use std::{
    fs::Permissions,
    os::unix::fs::PermissionsExt,
    sync::atomic::{AtomicUsize, Ordering::SeqCst},
};
use tempfile::TempDir;
type Test = Result<(), Box<dyn std::error::Error>>;

struct Desk {
    _root: TempDir,
    dir: SessionDirectory,
    log: Session,
}

fn input(id: &str, text: &str) -> Request {
    Request {
        id: id.into(),
        operator: "reader".into(),
        change: Change::Submit {
            lane: Lane::Steering,
            text: text.into(),
            configuration: "one".into(),
        },
    }
}
fn enqueue(log: &mut Session, req: Request) {
    let current = log.inputs().unwrap();
    log.change_inputs(&current, req).unwrap();
}
fn exchange(log: &mut Session) {
    log.apply(
        "begin",
        Action::Begin {
            prompt: "查馆藏".repeat(32),
        },
    )
    .unwrap();
    log.apply(
        "call",
        Action::Assistant {
            text: "查一楼".into(),
            calls: vec!["find".into()],
        },
    )
    .unwrap();
    log.apply(
        "found",
        Action::Observe {
            call: "find".into(),
            content: "A105".into(),
            failed: false,
        },
    )
    .unwrap();
    let correction = input("include", "加馆名");
    enqueue(log, correction.clone());
    let original = log.inputs().unwrap();
    log.commit_input(&original, &correction).unwrap();
    log.apply(
        "reply",
        Action::Assistant {
            text: "北馆 A105".into(),
            calls: vec![],
        },
    )
    .unwrap();
    log.apply(
        "ok",
        Action::Finish {
            success: true,
            reason: "ready".into(),
        },
    )
    .unwrap();
}
fn desk() -> Desk {
    let root = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let binding = Binding {
        session: "reading".into(),
        product: "books".into(),
        workspace: "library".into(),
        model: "demo".into(),
    };
    let mut log = SessionDirectory::scan(root.path())
        .unwrap()
        .create(binding)
        .unwrap();
    log.create_inputs().unwrap();
    exchange(&mut log);
    log.apply(
        "next",
        Action::Begin {
            prompt: "保留原文".into(),
        },
    )
    .unwrap();
    log.apply(
        "ask",
        Action::Assistant {
            text: String::new(),
            calls: vec!["fetch".into()],
        },
    )
    .unwrap();
    log.apply(
        "need",
        Action::Propose {
            call: "fetch".into(),
            version: "v1".into(),
            expires: 8,
            summary: "待批".into(),
        },
    )
    .unwrap();
    enqueue(&mut log, input("hold", "追加条件"));
    Desk {
        dir: SessionDirectory::scan(root.path()).unwrap(),
        _root: root,
        log,
    }
}

impl Desk {
    fn job(&mut self, cause: Cause) -> Job {
        let selected = self
            .dir
            .prepare_resume(&self.dir.summary("reading").unwrap())
            .unwrap();
        let snap = selected.snapshot();
        Job {
            session: "reading".into(),
            id: "digest-1".into(),
            scope: "north-v1".into(),
            cause,
            through: 6,
            bytes: 64,
            history: snap.history_checkpoint(snap.revision()).unwrap(),
            queue: Some(self.log.inputs().unwrap().checkpoint()),
        }
    }
}

#[derive(Default)]
struct Local(AtomicUsize);
impl Reducer<String> for Local {
    async fn reduce(&self, b: Batch<'_, String>) -> Result<Item<String>, Failure> {
        self.0.fetch_add(1, SeqCst);
        assert_eq!(b.items.len(), 1);
        let raw = &b.items[0].content;
        assert!(raw.contains("加馆名"));
        assert!(raw.contains("北馆 A105"));
        assert!(raw.contains(r#"["assistant","查一楼",["find"]]"#));
        assert!(raw.contains(r#"["tool","find","A105",false]"#));
        for private in ["待批", "追加条件", "保留原文", "reader", "include"] {
            assert!(!raw.contains(private))
        }
        let note = format!("{} 北馆 A105", b.reason);
        Ok(Item::new("summary", note.len() as u64, note))
    }
}

#[tokio::test]
async fn reload_without_mutating_the_original_or_pending_action() -> Test {
    let mut desk = desk();
    let original = desk.log.since(0)?.to_vec();
    let job = desk.job(Cause::Manual);
    let draft = prepare(
        &Coordinator::default(),
        job,
        &desk.dir,
        |_| true,
        &Local::default(),
        &Cancellation::new(),
    )
    .await?;
    assert_eq!(draft.text(), "manual 北馆 A105");
    let mut bytes = vec![];
    draft.confirm(
        &desk.dir,
        "north-v1",
        |job, s| job.through == 6 && s.ends_with("A105"),
        |raw| {
            bytes = raw.to_vec();
            Ok(())
        },
    )?;
    assert_eq!(desk.log.since(0)?, original);
    assert_eq!(desk.log.state(), &State::Pending(9));
    assert_eq!(desk.log.inputs()?.status("hold"), Some(Status::Queued));
    enqueue(&mut desk.log, input("later", "另一条"));
    desk.log.apply(
        "reject",
        Action::Decide {
            proposal: 9,
            approve: false,
            version: "v1".into(),
            now: 3,
        },
    )?;
    drop(desk.log);
    let read = reopen(&desk.dir, "digest-1", "north-v1", &bytes)?;
    assert_eq!(read.job().history.revision(), 9);
    assert_eq!(read.job().through, 6);
    let selected = desk.dir.prepare_resume(&desk.dir.summary("reading")?)?;
    assert_eq!(selected.snapshot().since(0)?[..9], original);
    assert_eq!(read.text(), "manual 北馆 A105");
    assert!(matches!(
        reopen(&desk.dir, "other", "north-v1", &bytes),
        Err(Error::Stale)
    ));
    assert!(matches!(
        reopen(&desk.dir, "digest-1", "north-v2", &bytes),
        Err(Error::Stale)
    ));
    assert!(matches!(
        reopen(&desk.dir, "digest-1", "north-v1", &bytes[..bytes.len() - 1]),
        Err(Error::Corrupt)
    ));
    Ok(())
}

#[tokio::test]
async fn original_or_queue_changed_discards_the_draft() -> Test {
    for queue in [true, false] {
        let mut d = desk();
        let j = d.job(Cause::Overflow);
        let draft = prepare(
            &Coordinator::default(),
            j,
            &d.dir,
            |_| true,
            &Local::default(),
            &Cancellation::new(),
        )
        .await?;
        assert_eq!(draft.text(), "overflow 北馆 A105");
        if queue {
            enqueue(&mut d.log, input("extra", "加作者"));
        } else {
            d.log.apply(
                "reject",
                Action::Decide {
                    proposal: 9,
                    approve: false,
                    version: "v1".into(),
                    now: 3,
                },
            )?;
        }
        assert_eq!(
            draft.confirm(&d.dir, "north-v1", |_, _| true, |_| panic!("stale")),
            Err(Fault::Source(Error::Stale))
        );
    }
    Ok(())
}

#[tokio::test]
async fn no_summary_permission_or_split_call_never_reaches_reducer() {
    let mut d = desk();
    let one = Coordinator::default();
    let local = Local::default();
    for (permit, end) in [(false, 6), (true, 2), (true, 4), (true, 9)] {
        let mut job = d.job(Cause::Manual);
        job.through = end;
        let result = prepare(&one, job, &d.dir, |_| permit, &local, &Cancellation::new()).await;
        assert!(matches!(
            result,
            Err(Fault::Source(Error::Denied | Error::State))
        ));
    }
    assert_eq!(local.0.load(SeqCst), 0);
}

struct Pause;
impl Reducer<String> for Pause {
    async fn reduce(&self, b: Batch<'_, String>) -> Result<Item<String>, Failure> {
        b.cancel.cancelled().await;
        Err(Failure::Unavailable)
    }
}

#[tokio::test]
async fn cancel_generation_and_cancel_before_commit() -> Test {
    let mut d = desk();
    let one = Coordinator::default();
    let stop = Cancellation::new();
    let job = d.job(Cause::Manual);
    let (result, ()) = tokio::join!(biased;prepare(&one,job,&d.dir,|_|true,&Pause,&stop),async{
        assert_eq!(one.status(),loushang::harness::context::reduction::Status::Reducing);
        stop.cancel();
    });
    assert!(matches!(result, Err(Fault::Cancelled)));
    let fresh = Cancellation::new();
    let mut request = d.job(Cause::Overflow);
    request.id = "new".into();
    let draft = prepare(&one, request, &d.dir, |_| true, &Local::default(), &fresh).await?;
    assert_eq!(
        draft.confirm(
            &d.dir,
            "north-v1",
            |_, _| {
                fresh.cancel();
                true
            },
            |_| panic!("cancelled")
        ),
        Err(Fault::Cancelled)
    );
    assert_eq!(d.log.state(), &State::Pending(9));
    Ok(())
}

#[tokio::test]
async fn change_while_reviewing_or_veto_does_not_publish() -> Test {
    for veto in [true, false] {
        let mut d = desk();
        let job = d.job(Cause::Manual);
        let draft = prepare(
            &Coordinator::default(),
            job,
            &d.dir,
            |_| true,
            &Local::default(),
            &Cancellation::new(),
        )
        .await?;
        let result = draft.confirm(
            &d.dir,
            "north-v1",
            |_, _| {
                if veto {
                    return false;
                }
                enqueue(&mut d.log, input("during", "新的要求"));
                true
            },
            |_| panic!("unapproved draft"),
        );
        assert_eq!(
            result,
            Err(Fault::Source(if veto {
                Error::Denied
            } else {
                Error::Stale
            }))
        );
    }
    Ok(())
}

struct Understates;
impl Reducer<String> for Understates {
    async fn reduce(&self, _: Batch<'_, String>) -> Result<Item<String>, Failure> {
        Ok(Item::new("invented", 1, "x".repeat(65)))
    }
}

#[tokio::test]
async fn independent_limit_and_store_errors() -> Test {
    let mut d = desk();
    let one = Coordinator::default();
    let token = Cancellation::new();
    let job = d.job(Cause::Manual);
    let result = prepare(&one, job, &d.dir, |_| true, &Understates, &token).await;
    assert!(matches!(result, Err(Fault::Source(Error::Invalid))));
    let mut job = d.job(Cause::Manual);
    job.id = "after".into();
    let draft = prepare(&one, job, &d.dir, |_| true, &Local::default(), &token).await?;
    assert_eq!(draft.job().id, "after");
    let mut commits = 0;
    let result = draft.confirm(
        &d.dir,
        "north-v1",
        |_, _| true,
        |_| {
            commits += 1;
            Err(Error::Io)
        },
    );
    assert_eq!(result, Err(Fault::Source(Error::Io)));
    assert_eq!(commits, 1);
    assert_eq!(d.log.state(), &State::Pending(9));
    Ok(())
}

struct StopHere;
impl Reducer<String> for StopHere {
    async fn reduce(&self, batch: Batch<'_, String>) -> Result<Item<String>, Failure> {
        batch.cancel.cancel();
        Err(Failure::Unavailable)
    }
}

#[tokio::test]
async fn cancelled_reducer_is_not_a_bad_history_boundary() -> Test {
    use loushang::harness::context::reduction::Status as Activity;
    let mut d = desk();
    let original = d.log.since(0)?.to_vec();
    let one = Coordinator::default();
    let parent = Cancellation::new();
    let job = d.job(Cause::Manual);
    let result = prepare(&one, job, &d.dir, |_| true, &StopHere, &parent).await;
    assert!(!parent.is_cancelled());
    assert_eq!(one.status(), Activity::Idle);
    assert_eq!(d.log.since(0)?, original);
    assert_eq!(result.err(), Some(Fault::Cancelled));
    let mut retry = d.job(Cause::Manual);
    retry.id = "again".into();
    let retry_draft = prepare(&one, retry, &d.dir, |_| true, &Local::default(), &parent).await?;
    assert_eq!(retry_draft.job().id, "again");
    Ok(())
}

#[tokio::test]
async fn preflight_cancel_does_not_consult_the_occupied_reducer() -> Test {
    use loushang::harness::context::reduction::{Error as ReductionError, Status as Activity};
    let mut d = desk();
    let one = Coordinator::default();
    let stop = Cancellation::new();
    let first = d.job(Cause::Manual);
    let mut second = d.job(Cause::Manual);
    second.id = "second".into();
    let mut third = d.job(Cause::Manual);
    third.id = "third".into();
    let original = d.log.since(0)?.to_vec();
    let other = Cancellation::new();
    let waiting = prepare(&one, first, &d.dir, |_| true, &Pause, &stop);
    let check = async {
        assert_eq!(one.status(), Activity::Reducing);
        other.cancel();
        let early = prepare(
            &one,
            second,
            &d.dir,
            |_| panic!("cancelled"),
            &Pause,
            &other,
        )
        .await;
        assert_eq!(early.err(), Some(Fault::Cancelled));
        let busy = prepare(&one, third, &d.dir, |_| true, &Pause, &Cancellation::new()).await;
        assert_eq!(busy.err(), Some(Fault::Reduction(ReductionError::Busy)));
        assert_eq!(one.status(), Activity::Reducing);
        stop.cancel();
    };
    let (result, ()) = tokio::join!(biased; waiting, check);
    assert_eq!(result.err(), Some(Fault::Cancelled));
    assert_eq!(one.status(), Activity::Idle);
    assert_eq!(d.log.since(0)?, original);
    Ok(())
}

struct Decline;
impl Reducer<String> for Decline {
    async fn reduce(&self, batch: Batch<'_, String>) -> Result<Item<String>, Failure> {
        let content = &batch.items[0].content;
        assert!(content.contains(r#"["assistant","",["fetch"]]"#));
        assert!(content.contains(r#"["declined","fetch"]"#));
        for omitted in [r#"["tool","fetch""#, "待批", "v1", "追加条件"] {
            assert!(!content.contains(omitted));
        }
        Ok(Item::new("brief", 8, "declined".to_owned()))
    }
}

#[tokio::test]
async fn declined_operation_has_a_paired_decision_without_an_execution_result() -> Test {
    let mut d = desk();
    d.log.apply(
        "refuse",
        Action::Decide {
            proposal: 9,
            approve: false,
            version: "v1".into(),
            now: 4,
        },
    )?;
    d.log.apply(
        "finish",
        Action::Finish {
            success: true,
            reason: "answered".into(),
        },
    )?;
    let mut job = d.job(Cause::Manual);
    job.through = 11;
    let draft = prepare(
        &Coordinator::default(),
        job,
        &d.dir,
        |_| true,
        &Decline,
        &Cancellation::new(),
    )
    .await?;
    assert_eq!(draft.text(), "declined");
    Ok(())
}

#[tokio::test]
async fn adding_a_queue_after_confirmation_requires_a_new_selection() -> Test {
    let (root, mut log) = isolated();
    log.apply(
        "open",
        Action::Begin {
            prompt: "查馆藏".repeat(20),
        },
    )?;
    log.apply(
        "done",
        Action::Finish {
            success: true,
            reason: "no action".into(),
        },
    )?;
    let dir = SessionDirectory::scan(root.path())?;
    let job = current(&dir, 2);
    let draft = prepare(
        &Coordinator::default(),
        job,
        &dir,
        |_| true,
        &Short,
        &Cancellation::new(),
    )
    .await?;
    let mut raw = vec![];
    draft.confirm(
        &dir,
        "desk",
        |_, _| true,
        |b| {
            raw = b.to_vec();
            Ok(())
        },
    )?;
    assert_eq!(reopen(&dir, "audit", "desk", &raw)?.text(), "done");
    let changed = [raw.as_slice(), b" "].concat();
    assert!(matches!(
        reopen(&dir, "audit", "desk", &changed),
        Err(Error::Corrupt)
    ));
    assert!(matches!(log.create_inputs(), Err(Error::State)));
    // Only the fixture can introduce an unexpected file after the first Begin.
    std::fs::File::create_new(root.path().join("order.inputs"))?;
    assert!(matches!(
        reopen(&dir, "audit", "desk", &raw),
        Err(Error::Stale)
    ));
    Ok(())
}

struct Short;
impl Reducer<String> for Short {
    async fn reduce(&self, _: Batch<'_, String>) -> Result<Item<String>, Failure> {
        Ok(Item::new("brief", 4, "done".into()))
    }
}

struct Mixed;
impl Reducer<String> for Mixed {
    async fn reduce(&self, b: Batch<'_, String>) -> Result<Item<String>, Failure> {
        let lines = b.items[0]
            .content
            .lines()
            .map(|s| serde_json::from_str::<serde_json::Value>(s).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            lines,
            [
                serde_json::json!(["user", "核实清单"]),
                serde_json::json!(["assistant", "先盘点", ["inventory", "order"]]),
                serde_json::json!(["tool", "inventory", "短缺两件", false]),
                serde_json::json!(["declined", "order"]),
            ]
        );
        Ok(Item::new("summary", 12, "未下订单".into()))
    }
}

fn isolated() -> (TempDir, Session) {
    let root = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let log = SessionDirectory::scan(root.path())
        .unwrap()
        .create(Binding {
            session: "order".into(),
            product: "supply".into(),
            workspace: "desk".into(),
            model: "demo".into(),
        })
        .unwrap();
    (root, log)
}

fn current(dir: &SessionDirectory, end: u64) -> Job {
    Job {
        id: "audit".into(),
        scope: "desk".into(),
        session: "order".into(),
        cause: Cause::Manual,
        history: dir
            .preview(&dir.summary("order").unwrap())
            .unwrap()
            .history_checkpoint(end)
            .unwrap(),
        through: end,
        bytes: 16,
        queue: None,
    }
}

fn mixed_history() -> Result<TempDir, Error> {
    let (root, mut log) = isolated();
    log.apply(
        "open",
        Action::Begin {
            prompt: "核实清单".into(),
        },
    )?;
    log.apply(
        "calls",
        Action::Assistant {
            text: "先盘点".into(),
            calls: vec!["inventory".into(), "order".into()],
        },
    )?;
    for (n, id) in [(3, "inventory"), (6, "order")] {
        log.apply(
            id,
            Action::Propose {
                call: id.into(),
                version: "private".into(),
                summary: "仅供审批".into(),
                expires: 42,
            },
        )?;
        log.apply(
            &format!("decision-{id}"),
            Action::Decide {
                proposal: n,
                approve: n == 3,
                version: "private".into(),
                now: 7,
            },
        )?;
        if n == 3 {
            log.apply(
                "observed",
                Action::Result {
                    call: id.into(),
                    content: "短缺两件".into(),
                    failed: false,
                },
            )?;
        }
    }
    log.apply(
        "finish",
        Action::Finish {
            success: true,
            reason: "ok".into(),
        },
    )?;
    Ok(root)
}

#[tokio::test]
async fn approved_and_declined_from_one_batch_stay_distinct() -> Test {
    let root = mixed_history()?;
    let dir = SessionDirectory::scan(root.path())?;
    let draft = prepare(
        &Coordinator::default(),
        current(&dir, 8),
        &dir,
        |_| true,
        &Mixed,
        &Cancellation::new(),
    )
    .await?;
    assert_eq!(draft.text(), "未下订单");
    Ok(())
}

#[tokio::test]
async fn input_limit_includes_json_escapes_and_last_separator() -> Test {
    const LIMIT: usize = 1024 * 1024;
    for excess in [0, 1] {
        let (root, mut log) = isolated();
        let overhead = "[\"user\",\"\\n\"]\n".len();
        let prompt = format!("\n{}", "x".repeat(LIMIT - overhead + excess));
        log.apply("first", Action::Begin { prompt })?;
        log.apply(
            "done",
            Action::Finish {
                success: true,
                reason: "ok".into(),
            },
        )?;
        let dir = SessionDirectory::scan(root.path())?;
        let result = prepare(
            &Coordinator::default(),
            current(&dir, 2),
            &dir,
            |_| true,
            &Short,
            &Cancellation::new(),
        )
        .await;
        if excess == 0 {
            assert_eq!(result?.text(), "done");
        } else {
            assert_eq!(result.err(), Some(Fault::Source(Error::Capacity)));
        }
    }
    Ok(())
}
