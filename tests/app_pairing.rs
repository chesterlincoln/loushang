#[path = "../examples/app_pairing/embed.rs"]
mod embed;
use embed::{Desk, settled, setup};
use loushang::{
    ai::Pairing,
    apphost::{App, Error, Phase},
    harness::{Action, Binding, Session, SessionDirectory, State},
};
use std::os::unix::fs::PermissionsExt;

fn private() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}

fn fresh(root: &tempfile::TempDir, binding: &Binding) -> Session {
    SessionDirectory::scan(root.path())
        .unwrap()
        .create(binding.clone())
        .unwrap()
}

#[tokio::test(flavor = "current_thread")]
async fn correction_retains_identity() {
    for fixed in [false, true] {
        let home = private();
        let (binding, mut turn, counts) = setup(fixed).unwrap();
        let reopen = || Session::open(home.path(), binding.clone()).unwrap();
        let load = || Session::inspect(home.path(), &binding).unwrap().unwrap();
        let product = || Desk(counts.clone());
        let mut wrong = turn.clone();
        wrong.options.pairing = Pairing::DropUnpaired;
        let reject = |session| {
            assert_eq!(
                App::open(session, product(), wrong.clone()).err(),
                Some(Error::StrictPairingRequired)
            );
        };
        reject(fresh(&home, &binding));
        assert_eq!(load().revision(), 0);
        assert_eq!(counts.read(), [0; 4]);

        turn.options.pairing = Pairing::Strict;
        let app = App::open(reopen(), product(), turn.clone()).unwrap();
        assert_eq!(app.observer().send("a", "question"), Err(Error::Denied));
        let writer = app.take_control().unwrap();
        assert_eq!(writer.view(0).unwrap().status, "就绪");
        assert_eq!(writer.send("a", "question"), Ok(true));
        let view = settled(&writer).await.unwrap();
        assert_eq!((view.phase, view.cursor), (Phase::Idle, 3));
        app.shutdown().await.unwrap();
        assert_eq!(writer.send("a", "question"), Err(Error::Closed));
        let before = load();
        let receipt = before.find("user/a").unwrap();
        assert_eq!(receipt.sequence, 1);
        assert_eq!(
            receipt.action,
            Action::Begin {
                prompt: "question".into()
            }
        );
        let log = before.since(0).unwrap();
        assert!(
            matches!(&log[1].action,Action::Assistant{text,calls} if text=="done" && calls.is_empty())
        );
        assert!(matches!(
            log[2].action,
            Action::Finish { success: true, .. }
        ));
        assert_eq!(counts.read(), [1, 1, usize::from(fixed), 1]);

        reject(reopen());
        assert_eq!(load().since(0).unwrap(), log);
        let app = App::open(reopen(), product(), turn).unwrap();
        let current = app.take_control().unwrap();
        assert_eq!(current.send("a", "question"), Ok(false));
        assert_eq!(current.send("a", "changed"), Err(Error::Conflict));
        assert_eq!(current.view(0).unwrap().phase, Phase::Idle);
        app.shutdown().await.unwrap();
        assert_eq!(reopen().since(0).unwrap(), log);
        assert_eq!(counts.read(), [1, 1, usize::from(fixed), 1]);
        println!("fixed={fixed} receipt=1 head=3 counts={:?}", counts.read());
    }
}

#[test]
fn revalidate_after_precheck_and_preserve_open_errors() {
    let home = private();
    let (binding, mut turn, counts) = setup(false).unwrap();
    assert_eq!(App::check_pairing(&turn), Ok(()));
    turn.options.pairing = Pairing::DropUnpaired;
    turn.include_history = true;
    turn.options.cancellation.cancel();
    assert_eq!(App::check_pairing(&turn), Err(Error::StrictPairingRequired));
    assert_eq!(std::fs::read_dir(home.path()).unwrap().count(), 0);
    let open = |session| App::open(session, Desk(counts.clone()), turn.clone()).err();
    let mut other = binding.clone();
    other.model = "elsewhere".into();
    assert_eq!(open(fresh(&private(), &other)), Some(Error::Conflict));
    let mut busy = fresh(&home, &binding);
    busy.apply(
        "user/b",
        Action::Begin {
            prompt: "sensitive".into(),
        },
    )
    .unwrap();
    assert_eq!(open(busy), Some(Error::Busy));
    let error = open(fresh(&private(), &binding)).unwrap();
    assert_eq!(error, Error::StrictPairingRequired);
    assert_eq!(error.to_string(), "application StrictPairingRequired");
    let old = Session::inspect(home.path(), &binding).unwrap().unwrap();
    assert_eq!((old.state(), old.revision()), (&State::Running, 1));
    assert_eq!(counts.read(), [0; 4]);
}

#[tokio::test(flavor = "current_thread")]
async fn unresolved_remains_frozen() {
    use Action::*;
    let home = private();
    let (binding, mut turn, counts) = setup(false).unwrap();
    let mut session = fresh(&home, &binding);
    for (id, action) in [
        ("user/a", Begin { prompt: "q".into() }),
        (
            "answer",
            Assistant {
                text: String::new(),
                calls: vec!["local".into()],
            },
        ),
        (
            "ask",
            Propose {
                call: "local".into(),
                summary: "local".into(),
                version: "1".into(),
                expires: 10,
            },
        ),
        (
            "allow",
            Decide {
                proposal: 3,
                approve: true,
                version: "1".into(),
                now: 1,
            },
        ),
        ("lost", Interrupt),
    ] {
        session.apply(id, action).unwrap();
    }
    let before = session.since(0).unwrap().to_vec();
    turn.options.pairing = Pairing::DropUnpaired;
    assert_eq!(
        App::open(session, Desk(counts.clone()), turn.clone()).err(),
        Some(Error::StrictPairingRequired)
    );
    turn.options.pairing = Pairing::Strict;
    let reopen = || Session::open(home.path(), binding.clone()).unwrap();
    let app = App::open(reopen(), Desk(counts.clone()), turn.clone()).unwrap();
    let writer = app.take_control().unwrap();
    assert_eq!(writer.send("a", "q"), Ok(false));
    assert_eq!(writer.send("new", "q"), Err(Error::Busy));
    let view = writer.view(0).unwrap();
    assert_eq!(view.phase, Phase::Unresolved);
    assert_eq!(view.status, "结果不明，等待原执行方确认");
    app.shutdown().await.unwrap();
    assert_eq!(reopen().since(0).unwrap(), before);
    assert_eq!(counts.read(), [0; 4]);

    let mut session = reopen();
    session
        .apply(
            "note",
            Note {
                note: "verify externally".into(),
            },
        )
        .unwrap();
    let noted = session.since(0).unwrap().to_vec();
    let app = App::open(session, Desk(counts.clone()), turn).unwrap();
    let current = app.take_control().unwrap();
    let view = current.view(0).unwrap();
    assert_eq!(view.phase, Phase::Unresolved);
    assert!(view.note_recorded);
    assert_eq!(view.status, "已记录备注，仍待执行方确认");
    assert_eq!(current.send("a", "q"), Ok(false));
    assert_eq!(current.send("new", "q"), Err(Error::Busy));
    app.shutdown().await.unwrap();
    assert_eq!(reopen().since(0).unwrap(), noted);
    assert_eq!(counts.read(), [0; 4]);
}

#[test]
fn unknown_source_missing_action_or_conflict_do_not_prove_absence() {
    use loushang::harness::{Error as Store, ForkPoint};
    let home = private();
    let (binding, _, _) = setup(false).unwrap();
    let inspect = || Session::inspect(home.path(), &binding);
    assert!(inspect().unwrap().is_none());
    assert_eq!(std::fs::read_dir(home.path()).unwrap().count(), 0);

    let mut writer = fresh(&home, &binding);
    let empty = inspect().unwrap().unwrap();
    assert_eq!(embed::receipt(&empty, &binding, "a", "q"), Ok(None));
    writer
        .apply("user/a", Action::Begin { prompt: "q".into() })
        .unwrap();
    writer.apply("user/b", Action::Interrupt).unwrap();
    let written = inspect().unwrap().unwrap();
    assert_eq!(embed::receipt(&written, &binding, "a", "q"), Ok(Some(1)));
    assert_eq!(
        embed::receipt(&written, &binding, "a", "Q"),
        Err(Store::Conflict)
    );
    assert_eq!(
        embed::receipt(&written, &binding, "b", "q"),
        Err(Store::Conflict)
    );
    assert_eq!(embed::receipt(&empty, &binding, "a", "q"), Ok(None));
    drop(writer);

    let mut other = binding.clone();
    other.workspace = "different".into();
    assert_eq!(
        Session::inspect(home.path(), &other).err(),
        Some(Store::Binding)
    );
    assert_eq!(
        embed::receipt(&written, &other, "a", "q"),
        Err(Store::Binding)
    );
    let index = SessionDirectory::scan(home.path()).unwrap();
    let summary = index.summary(&binding.session).unwrap();
    let branch = index.fork(&summary, ForkPoint::Tip, "branch").unwrap();
    let snapshot = Session::inspect(home.path(), branch.binding())
        .unwrap()
        .unwrap();
    assert_eq!(snapshot.ancestry().len(), 1);
    assert_eq!(
        embed::receipt(&snapshot, branch.binding(), "a", "q"),
        Err(Store::Binding)
    );
    std::fs::set_permissions(home.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(inspect().err(), Some(Store::Denied));
    std::fs::set_permissions(home.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(inspect().unwrap().unwrap().since(0), written.since(0));
}

#[tokio::test(flavor = "current_thread")]
async fn in_flight_is_not_absent_and_replay_does_not_restart() {
    use loushang::harness::Error as Store;
    let home = private();
    let (binding, turn, counts) = setup(true).unwrap();
    let app = App::open(fresh(&home, &binding), Desk(counts.clone()), turn.clone()).unwrap();
    let writer = app.take_control().unwrap();
    assert_eq!(writer.send("a", "q"), Ok(true));
    let inspect = || Session::inspect(home.path(), &binding).unwrap().unwrap();
    // On the current-thread runtime the worker hasn't run yet.
    assert_eq!(embed::receipt(&inspect(), &binding, "a", "q"), Ok(None));
    let index = SessionDirectory::scan(home.path()).unwrap();
    let select = || {
        index
            .prepare_resume(&index.summary(&binding.session).unwrap())
            .unwrap()
    };
    let old = select();
    assert_eq!(select().resume().err(), Some(Store::Busy));
    let next = app.take_control().unwrap();
    assert_eq!(writer.cancel(), Err(Error::Denied));
    assert_eq!(writer.send("a", "q"), Err(Error::Denied));
    assert_eq!(settled(&next).await.unwrap().status, "已停止");
    app.shutdown().await.unwrap();
    assert_eq!(old.resume().err(), Some(Store::Stale));

    let confirmed = inspect();
    let before = confirmed.since(0).unwrap();
    assert_eq!(embed::receipt(&confirmed, &binding, "a", "q"), Ok(Some(1)));
    assert!(matches!(
        before,
        [
            _,
            loushang::harness::Entry {
                action: Action::Finish { success: false, .. },
                ..
            }
        ]
    ));
    let plan = select();
    assert_eq!(
        embed::receipt(plan.snapshot(), &binding, "a", "q"),
        Ok(Some(1))
    );
    let app = App::open(plan.resume().unwrap(), Desk(counts.clone()), turn).unwrap();
    let new = app.take_control().unwrap();
    assert_eq!(new.send("a", "q"), Ok(false));
    assert_eq!(new.send("a", "changed"), Err(Error::Conflict));
    app.shutdown().await.unwrap();
    assert_eq!(inspect().since(0).unwrap(), before);
    assert_eq!(counts.read(), [1, 0, 0, 0]);
}

#[test]
fn replacing_the_directory_invalidates_the_verified_selection() {
    use loushang::harness::Error as Store;
    let root = private();
    let path = root.path().join("original");
    let moved = root.path().join("moved");
    let create = || {
        std::fs::create_dir(&path).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
        SessionDirectory::scan(&path).unwrap()
    };
    let (binding, _, _) = setup(false).unwrap();
    let index = create();
    let mut original = index.create(binding.clone()).unwrap();
    original
        .apply("user/a", Action::Begin { prompt: "q".into() })
        .unwrap();
    original.apply("stop", Action::Interrupt).unwrap();
    drop(original);
    let selected = SessionDirectory::scan(&path).unwrap();
    let plan = selected
        .prepare_resume(&selected.summary(&binding.session).unwrap())
        .unwrap();
    assert_eq!(
        embed::receipt(plan.snapshot(), &binding, "a", "q"),
        Ok(Some(1))
    );
    std::fs::rename(&path, &moved).unwrap();
    drop(create().create(binding.clone()).unwrap());
    assert_eq!(plan.resume().err(), Some(Store::Stale));
    let replacement = Session::inspect(&path, &binding).unwrap().unwrap();
    assert_eq!(replacement.revision(), 0);
    let old = Session::inspect(&moved, &binding).unwrap().unwrap();
    assert_eq!(embed::receipt(&old, &binding, "a", "q"), Ok(Some(1)));
    assert_eq!(old.revision(), 2);
}

#[tokio::test(flavor = "current_thread")]
async fn loss_of_writer_is_still_a_storage_fault() {
    let home = private();
    let (binding, turn, counts) = setup(true).unwrap();
    let app = App::open(fresh(&home, &binding), Desk(counts.clone()), turn).unwrap();
    let writer = app.take_control().unwrap();
    std::fs::set_permissions(home.path(), std::fs::Permissions::from_mode(0o500)).unwrap();
    assert_eq!(writer.send("a", "q"), Ok(true));
    let view = settled(&writer).await.unwrap();
    assert_eq!(view.phase, Phase::Fault);
    assert_eq!(view.status, "记录不可用，请重新打开会话核实");
    app.shutdown().await.unwrap();
    std::fs::set_permissions(home.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(
        Session::inspect(home.path(), &binding)
            .unwrap()
            .unwrap()
            .revision(),
        0
    );
    assert_eq!(counts.read(), [0; 4]);
}
