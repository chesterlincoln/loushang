use loushang::harness::{
    children::{Access, Children, Close, Phase, Progress, Worker},
    registry::Error,
};
use std::{cell::RefCell, collections::VecDeque, rc::Rc};

type Log = Rc<RefCell<Vec<String>>>;
type Action = Result<Progress, &'static str>;

struct Recorder {
    name: &'static str,
    log: Log,
    stops: VecDeque<Action>,
    disposals: VecDeque<Action>,
}

impl Recorder {
    fn new(name: &'static str, log: &Log) -> Self {
        Self {
            name,
            log: log.clone(),
            stops: Default::default(),
            disposals: Default::default(),
        }
    }
    fn record(&self, event: &str) {
        self.log.borrow_mut().push(format!("{} {event}", self.name));
    }
}

impl Worker for Recorder {
    type Input = &'static str;
    type Error = &'static str;
    fn deliver(&mut self, input: Self::Input) -> Result<(), Self::Error> {
        self.record(input);
        if input == "busy" {
            Err("not ready")
        } else {
            Ok(())
        }
    }
    fn try_stop(&mut self) -> Action {
        self.record("stop");
        self.stops.pop_front().unwrap_or(Ok(Progress::Done))
    }
    fn try_dispose(&mut self) -> Action {
        self.record("dispose");
        self.disposals.pop_front().unwrap_or(Ok(Progress::Done))
    }
}

#[test]
fn factory_has_a_slot_and_failure_rolls_back() {
    let log = Log::default();
    let mut team = Children::new(2, 1).unwrap();
    let root = team.root();
    let child = || Ok(Recorder::new("report", &log));
    assert_eq!(
        team.attach(&root, "x", || Err("config")),
        Err(Access::Worker("config"))
    );
    let x = team.attach(&root, "x", child).unwrap();
    assert_eq!(
        team.attach(&root, "y", || panic!("no quota")),
        Err(Access::Registry(Error::Capacity))
    );
    assert_eq!(
        team.attach(&x, "y", child),
        Err(Access::Registry(Error::Depth))
    );
    assert_eq!(team.deliver(&x, "busy"), Err(Access::Worker("not ready")));
    assert_eq!(team.deliver(&x, "start"), Ok(()));
    assert_eq!(team.close_step(&x), Close::Released(x));
    assert_eq!(
        *log.borrow(),
        [
            "report busy",
            "report start",
            "report stop",
            "report dispose"
        ]
    );
}

#[test]
fn delayed_requests_never_move_to_a_reused_name() {
    let log = Log::default();
    let mut team = Children::new(2, 1).unwrap();
    let root = team.root();
    let child = || Ok(Recorder::new("data", &log));
    assert_eq!(team.deliver(&root, "no"), Err(Access::Root));
    assert_eq!(team.close_step(&root), Close::Root);
    let old = team.attach(&root, "data", child).unwrap();
    assert_eq!(team.close_step(&old), Close::Released(old.clone()));
    let fresh = team.attach(&root, "data", child).unwrap();
    let other = Children::<Recorder>::new(2, 1).unwrap().root();
    for wrong in [old, other] {
        assert_eq!(team.close_step(&wrong), Close::Absent);
        assert_eq!(
            team.deliver(&wrong, "old"),
            Err(Access::Registry(Error::Stale))
        );
        assert_eq!(
            team.attach(&wrong, "y", child),
            Err(Access::Registry(Error::Stale))
        );
    }
    team.deliver(&fresh, "new").unwrap();
    assert_eq!(team.close_step(&fresh), Close::Released(fresh));
    assert_eq!(
        *log.borrow(),
        [
            "data stop",
            "data dispose",
            "data new",
            "data stop",
            "data dispose"
        ]
    );
}

#[test]
fn closing_seals_the_subtree_and_preserves_the_original_owner() {
    let log = Log::default();
    let mut team = Children::new(5, 3).unwrap();
    let root = team.root();
    let add = |name| Ok(Recorder::new(name, &log));
    let parent = team.attach(&root, "p", || add("p")).unwrap();
    let z = team.attach(&parent, "z", || add("z")).unwrap();
    let a = team.attach(&parent, "a", || add("a")).unwrap();
    let leaf = team
        .attach(&a, "b", || {
            Ok(Recorder {
                stops: [Ok(Progress::Pending), Err("join"), Ok(Progress::Done)].into(),
                disposals: [Err("release"), Ok(Progress::Pending), Ok(Progress::Done)].into(),
                ..Recorder::new("b", &log)
            })
        })
        .unwrap();
    assert!(team.closing().is_empty());
    assert_eq!(
        team.close_step(&parent),
        Close::Waiting(leaf.clone(), Phase::Stop)
    );
    assert_eq!(
        team.closing(),
        [leaf.clone(), a.clone(), z.clone(), parent.clone()]
    );
    for id in team.closing() {
        assert_eq!(team.deliver(&id, "late"), Err(Access::Closing));
        assert_eq!(
            team.attach(&id, "x", || panic!("sealed")),
            Err(Access::Closing)
        );
    }
    assert_eq!(
        team.close_step(&parent),
        Close::Failed(leaf.clone(), Phase::Stop, "join")
    );
    assert_eq!(
        team.close_step(&parent),
        Close::Failed(leaf.clone(), Phase::Dispose, "release")
    );
    assert_eq!(
        team.attach(&root, "new", || add("new")),
        Err(Access::Registry(Error::Capacity))
    );
    assert_eq!(
        team.close_step(&parent),
        Close::Waiting(leaf.clone(), Phase::Dispose)
    );
    assert_eq!(team.close_step(&parent), Close::Released(leaf));
    let next = team.attach(&root, "new", || add("new")).unwrap();
    team.deliver(&next, "run").unwrap();
    for id in [a, z, parent.clone()] {
        assert_eq!(team.close_step(&parent), Close::Released(id));
    }
    assert!(team.closing().is_empty());
    assert_eq!(team.close_step(&next), Close::Released(next));
    assert_eq!(
        *log.borrow(),
        [
            "b stop",
            "b stop",
            "b stop",
            "b dispose",
            "b dispose",
            "b dispose",
            "new run",
            "a stop",
            "a dispose",
            "z stop",
            "z dispose",
            "p stop",
            "p dispose",
            "new stop",
            "new dispose"
        ]
    );
}

#[test]
fn another_branch_can_work_while_the_original_waiter_is_gone() {
    let log = Log::default();
    let mut team = Children::new(5, 2).unwrap();
    let root = team.root();
    let p = team
        .attach(&root, "p", || Ok(Recorder::new("parent", &log)))
        .unwrap();
    let leaf = team
        .attach(&p, "work", || {
            Ok(Recorder {
                disposals: [Ok(Progress::Pending)].into(),
                ..Recorder::new("child", &log)
            })
        })
        .unwrap();
    let q = team
        .attach(&root, "p1", || Ok(Recorder::new("sibling", &log)))
        .unwrap();
    assert_eq!(
        team.close_step(&p),
        Close::Waiting(leaf.clone(), Phase::Dispose)
    );
    let independent = team
        .attach(&q, "work", || Ok(Recorder::new("separate", &log)))
        .unwrap();
    team.deliver(&independent, "review").unwrap();
    assert_eq!(team.closing(), [leaf, p]);
    for pending in team.closing() {
        assert_eq!(team.close_step(&pending), Close::Released(pending));
    }
    assert_eq!(team.close_step(&q), Close::Released(independent));
    assert_eq!(team.close_step(&q), Close::Released(q));
    assert_eq!(
        *log.borrow(),
        [
            "child stop",
            "child dispose",
            "separate review",
            "child dispose",
            "parent stop",
            "parent dispose",
            "separate stop",
            "separate dispose",
            "sibling stop",
            "sibling dispose"
        ]
    );
}

#[test]
fn invalid_names_and_duplicate_requests_are_not_capacity_errors() {
    assert!(matches!(
        Children::<Recorder>::new(0, 1),
        Err(Error::Capacity)
    ));
    let mut team = Children::new(2, 1).unwrap();
    let root = team.root();
    let worker = team
        .attach(&root, "x", || Ok(Recorder::new("x", &Log::default())))
        .unwrap();
    for (name, error) in [("X", Error::InvalidName), ("x", Error::Conflict)] {
        assert_eq!(
            team.attach(&root, name, || panic!("unadmitted")),
            Err(Access::Registry(error))
        );
    }
    assert_eq!(team.close_step(&worker), Close::Released(worker));
}

#[test]
fn parent_can_resume_child_disposal_without_repeating_stop() {
    let log = Log::default();
    let mut team = Children::new(3, 2).unwrap();
    let parent = team
        .attach(&team.root(), "p", || Ok(Recorder::new("p", &log)))
        .unwrap();
    let id = team
        .attach(&parent, "x", || {
            Ok(Recorder {
                disposals: [Err("busy")].into(),
                ..Recorder::new("x", &log)
            })
        })
        .unwrap();
    assert_eq!(
        team.close_step(&id),
        Close::Failed(id.clone(), Phase::Dispose, "busy")
    );
    assert_eq!(team.closing(), std::slice::from_ref(&id));
    // The scheduler has now checked the failure and permits another attempt.
    assert_eq!(team.close_step(&parent), Close::Released(id));
    assert_eq!(team.close_step(&parent), Close::Released(parent));
    assert_eq!(
        *log.borrow(),
        ["x stop", "x dispose", "x dispose", "p stop", "p dispose"]
    );
}

mod threaded {
    use super::*;
    use std::cell::Cell;
    use std::sync::mpsc::{SyncSender, sync_channel};
    use std::time::Duration;

    struct Task<'a> {
        commands: SyncSender<&'static str>,
        stopping: bool,
        joined: &'a Cell<bool>,
        lease: Option<Rc<()>>,
        can_report: &'a Cell<bool>,
        releases: &'a Cell<u32>,
    }

    impl Worker for Task<'_> {
        type Input = &'static str;
        type Error = &'static str;
        fn deliver(&mut self, command: Self::Input) -> Result<(), Self::Error> {
            self.commands.try_send(command).map_err(|_| "queue")
        }
        fn try_stop(&mut self) -> Action {
            if !self.stopping {
                self.deliver("stop")?;
                self.stopping = true;
            }
            Ok(if self.joined.get() {
                Progress::Done
            } else {
                Progress::Pending
            })
        }
        fn try_dispose(&mut self) -> Action {
            if self.lease.take().is_some() {
                self.releases.set(self.releases.get() + 1);
            }
            if !self.can_report.get() {
                return Err("handoff");
            }
            Ok(Progress::Done)
        }
    }

    #[test]
    fn real_executor_must_exit_before_disposal_and_handoff_before_reuse() {
        let (commands, queue) = sync_channel(2);
        let (allow_exit, gate) = sync_channel(1);
        let timeout = Duration::from_secs(5);
        let executor = std::thread::spawn(move || {
            assert_eq!(queue.recv_timeout(timeout), Ok("run"));
            assert_eq!(queue.recv_timeout(timeout), Ok("stop"));
            gate.recv_timeout(timeout).unwrap();
        });
        let joined = Cell::new(false);
        let can_report = Cell::new(false);
        let releases = Cell::new(0);
        let lease = Rc::new(());
        let observer = Rc::downgrade(&lease);
        let mut team = Children::new(2, 1).unwrap();
        let root = team.root();
        let id = team
            .attach(&root, "worker", || {
                Ok(Task {
                    commands,
                    stopping: false,
                    joined: &joined,
                    lease: Some(lease),
                    can_report: &can_report,
                    releases: &releases,
                })
            })
            .unwrap();
        team.deliver(&id, "run").unwrap();
        assert_eq!(
            team.close_step(&id),
            Close::Waiting(id.clone(), Phase::Stop)
        );
        assert_eq!(team.closing(), std::slice::from_ref(&id));
        assert!(observer.upgrade().is_some());
        assert!(!executor.is_finished());
        allow_exit.send(()).unwrap();
        executor.join().unwrap();
        joined.set(true);
        assert_eq!(
            team.close_step(&id),
            Close::Failed(id.clone(), Phase::Dispose, "handoff")
        );
        assert!(observer.upgrade().is_none());
        assert_eq!(releases.get(), 1);
        assert_eq!(
            team.attach(&root, "other", || panic!("no slot")),
            Err(Access::Registry(Error::Capacity))
        );
        assert_eq!(
            team.attach(&root, "worker", || panic!("same name")),
            Err(Access::Registry(Error::Conflict))
        );
        assert_eq!(team.deliver(&id, "run"), Err(Access::Closing));
        can_report.set(true);
        assert_eq!(team.close_step(&id), Close::Released(id));
        assert_eq!(releases.get(), 1);
        assert!(team.closing().is_empty());
        assert_eq!(
            team.attach(&root, "worker", || Err("factory reached")),
            Err(Access::Worker("factory reached"))
        );
    }
}
