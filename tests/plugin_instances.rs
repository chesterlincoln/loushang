use loushang::harness::plugins::{
    self,
    assembly::{self, Grant, Plan, Reject},
    instances::{Dependency, Error, Fault, Instance, Phase, Request, Runtime},
    manifest::{self, Candidate, Directory, Source},
};
use std::{cell::RefCell, path::PathBuf, rc::Rc};

const A:&[u8]=br#"{"version":1,"id":"a","capabilities":[{"name":"alpha","operation":"read","description":"first"}]}"#;
const B:&[u8]=br#"{"version":1,"id":"b","capabilities":[{"name":"beta","operation":"read","description":"second"}]}"#;
const C:&[u8]=br#"{"version":1,"id":"c","dependencies":["b","a"],"capabilities":[{"name":"lookup","operation":"read","description":"index"},{"name":"search","operation":"read","description":"alias"}]}"#;
const SOURCES: [(&str, &[u8]); 3] = [("third", C), ("second", B), ("first", A)];

fn items() -> Vec<Candidate> {
    SOURCES
        .iter()
        .map(|(id, bytes)| Candidate::builtin(id, bytes).unwrap())
        .collect()
}
fn grant(plan: &Plan) -> Vec<Grant> {
    items()
        .iter()
        .map(|p| plan.grant(p.source(), p.revision(), &["read"]).unwrap())
        .collect()
}
fn plan(host: &Runtime<Entry>) -> (Plan, Vec<Grant>) {
    let p = host.prepare(items()).unwrap();
    let grants = grant(&p);
    (p, grants)
}
fn host() -> Runtime<Entry> {
    Runtime::new(&["read"]).unwrap()
}

type Events = Rc<RefCell<Vec<String>>>;
struct Entry {
    id: String,
    value: String,
    calls: usize,
    log: Events,
    _directory: tempfile::TempDir,
}
impl Drop for Entry {
    fn drop(&mut self) {
        self.log.borrow_mut().push(format!("-{}", self.id));
    }
}
impl Instance for Entry {
    type Data = str;
    fn data(&self) -> &str {
        &self.value
    }
    fn invoke(&mut self, r: Request<'_>) -> Result<String, Fault> {
        self.calls += 1;
        self.log
            .borrow_mut()
            .push(format!("{}#{}", self.id, self.calls));
        assert_eq!(r.operation, if self.id == "new" { "other" } else { "read" });
        match r.input {
            "lost" => Err(Fault::Unknown),
            "bad" => Err(Fault::InvalidInput),
            _ => Ok(format!(
                "{}:{}:{}:{}",
                self.value, r.name, r.input, self.calls
            )),
        }
    }
}
#[derive(Default)]
struct Probe {
    log: Events,
    paths: RefCell<Vec<PathBuf>>,
}
impl Probe {
    fn live(&self) -> Vec<bool> {
        self.paths
            .borrow()
            .iter()
            .map(|p| p.try_exists().unwrap())
            .collect()
    }
    fn events(&self) -> Vec<String> {
        self.log.borrow().clone()
    }
    fn activate(&self, p: &Candidate, deps: &[Dependency<'_, str>], version: &str) -> Entry {
        let id = format!("{}{}", p.revision().id, version);
        let value = if p.revision().id == "c" {
            assert_eq!(
                deps.iter()
                    .map(|d| d.candidate.revision().id.as_str())
                    .collect::<Vec<_>>(),
                ["b", "a"]
            );
            format!("{}-{}", deps[0].data, deps[1].data)
        } else {
            assert!(deps.is_empty());
            id.clone()
        };
        let directory = tempfile::tempdir().unwrap();
        self.paths.borrow_mut().push(directory.path().to_owned());
        self.log.borrow_mut().push(format!("+{id}"));
        Entry {
            id,
            value,
            calls: 0,
            log: self.log.clone(),
            _directory: directory,
        }
    }
    fn install(&self, host: &mut Runtime<Entry>, version: &str) {
        let (p, g) = plan(host);
        let mut checks = vec![];
        host.replace(
            p,
            g,
            |phase, ordered| {
                assert_eq!(
                    ordered
                        .iter()
                        .map(|p| p.revision().id.as_str())
                        .collect::<Vec<_>>(),
                    ["a", "b", "c"]
                );
                checks.push(phase);
                Ok(())
            },
            |p, deps| Ok(self.activate(p, deps, version)),
        )
        .unwrap();
        assert_eq!(checks, [Phase::Start, Phase::Commit]);
    }
}

#[test]
fn invalid_or_cross_attempt_permissions_never_reach_host_callbacks() {
    let mut h = host();
    let (p, _) = plan(&h);
    let (_, other) = plan(&h);
    let (q, mut missing) = plan(&h);
    missing.pop();
    let (r, mut repeated) = plan(&h);
    repeated.pop();
    repeated.push(grant(&r).remove(0));
    for (attempt, grants) in [(p, other), (q, missing), (r, repeated)] {
        assert_eq!(
            h.replace(attempt, grants, |_, _| panic!(), |_, _| panic!()),
            Err(Error::Assembly(assembly::Error::Denied))
        );
    }
    assert!(h.composition().is_empty());
    let mut incomplete = items();
    incomplete.pop();
    assert!(matches!(
        h.prepare(incomplete),
        Err(manifest::Error::Missing(0, 1))
    ));
}

#[test]
fn no_factory_before_start_and_old_service_survives_budget_denial() {
    let mut h = host();
    let resources = Probe::default();
    resources.install(&mut h, "1");
    let handle = h.bind("lookup").unwrap();
    let (p, g) = plan(&h);
    assert_eq!(
        h.replace(
            p,
            g,
            |phase, _| {
                assert_eq!(phase, Phase::Start);
                Err(Reject::Budget)
            },
            |_, _| panic!()
        ),
        Err(Error::Assembly(assembly::Error::Rejected(Reject::Budget)))
    );
    assert_eq!(resources.live(), [true; 3]);
    assert_eq!(
        h.invoke(&handle, "book", |_, _| Ok(())).unwrap(),
        "b1-a1:lookup:book:1"
    );
}

#[test]
fn failure_uses_original_index_unwinds_only_the_new_group_and_does_not_commit() {
    let mut h = host();
    let resources = Probe::default();
    resources.install(&mut h, "1");
    let handle = h.bind("lookup").unwrap();
    let (p, g) = plan(&h);
    let error = h.replace(
        p,
        g,
        |phase, _| {
            assert_eq!(phase, Phase::Start);
            Ok(())
        },
        |item, deps| {
            if item.revision().id == "c" {
                Err(Fault::Unsupported)
            } else {
                Ok(resources.activate(item, deps, "2"))
            }
        },
    );
    assert_eq!(
        error,
        Err(Error::Activation {
            index: 0,
            fault: Fault::Unsupported
        })
    );
    assert_eq!(
        resources.events(),
        ["+a1", "+b1", "+c1", "+a2", "+b2", "-b2", "-a2"]
    );
    assert_eq!(resources.live(), [true, true, true, false, false]);
    assert_eq!(
        h.invoke(&handle, "x", |_, _| Ok(())).unwrap(),
        "b1-a1:lookup:x:1"
    );
}

#[test]
fn late_cancellation_rolls_back_all_then_replacement_refreshes_every_instance() {
    let mut h = host();
    let resources = Probe::default();
    resources.install(&mut h, "1");
    let handle = h.bind("lookup").unwrap();
    let (p, g) = plan(&h);
    let error = h.replace(
        p,
        g,
        |phase, _| match phase {
            Phase::Start => Ok(()),
            Phase::Commit => {
                assert_eq!(resources.live(), [true; 6]);
                Err(Reject::Cancelled)
            }
        },
        |item, deps| Ok(resources.activate(item, deps, "2")),
    );
    assert_eq!(
        error,
        Err(Error::Assembly(assembly::Error::Rejected(
            Reject::Cancelled
        )))
    );
    assert_eq!(
        resources.events(),
        [
            "+a1", "+b1", "+c1", "+a2", "+b2", "+c2", "-c2", "-b2", "-a2"
        ]
    );
    assert_eq!(resources.live(), [true, true, true, false, false, false]);
    assert_eq!(
        h.invoke(&handle, "x", |_, _| Ok(())).unwrap(),
        "b1-a1:lookup:x:1"
    );
    let (stale, grants) = plan(&h);
    resources.install(&mut h, "3");
    assert_eq!(
        &resources.events()[10..],
        ["+a3", "+b3", "+c3", "-c1", "-b1", "-a1"]
    );
    assert_eq!(
        resources.live(),
        [false, false, false, false, false, false, true, true, true]
    );
    assert_eq!(
        h.replace(stale, grants, |_, _| panic!(), |_, _| panic!()),
        Err(Error::Assembly(assembly::Error::Stale))
    );
    assert_eq!(h.invoke(&handle, "x", |_, _| panic!()), Err(Error::Stale));
    let new = h.bind("lookup").unwrap();
    assert_eq!(
        h.invoke(&new, "x", |_, _| Ok(())).unwrap(),
        "b3-a3:lookup:x:1"
    );
}

#[test]
fn per_call_authority_observes_the_frozen_source_alias_operation_and_arguments() {
    let mut h = host();
    let resources = Probe::default();
    resources.install(&mut h, "1");
    let handle = h.bind("lookup").unwrap();
    let alias = h.bind("search").unwrap();
    let mut approvals = 0;
    let mut policy = |item: &Candidate, r: Request<'_>| {
        approvals += 1;
        assert_eq!(item.source(), &Source::Builtin("third".into()));
        assert_eq!(item.revision(), items()[0].revision());
        assert_eq!(r.operation, "read");
        if r.name == "lookup" && r.input == "ok" {
            Ok(())
        } else {
            Err(Reject::Product)
        }
    };
    assert_eq!(
        h.invoke(&handle, "secret", &mut policy),
        Err(Error::Rejected(Reject::Product))
    );
    assert_eq!(
        h.invoke(&alias, "ok", &mut policy),
        Err(Error::Rejected(Reject::Product))
    );
    assert_eq!(
        h.invoke(&handle, "ok", &mut policy).unwrap(),
        "b1-a1:lookup:ok:1"
    );
    assert_eq!(approvals, 3);
    assert_eq!(resources.events(), ["+a1", "+b1", "+c1", "c1#1"]);
    assert_eq!(
        h.invoke(&alias, "ok", |_, _| Ok(())).unwrap(),
        "b1-a1:search:ok:2"
    );
}

#[test]
fn errors_are_not_retried_or_shared_with_unrelated_instances() {
    let mut h = host();
    let resources = Probe::default();
    resources.install(&mut h, "1");
    let handle = h.bind("lookup").unwrap();
    assert_eq!(
        h.invoke(&handle, "bad", |_, _| Ok(())),
        Err(Error::Execution(Fault::InvalidInput))
    );
    assert_eq!(
        h.invoke(&handle, "lost", |_, _| Ok(())),
        Err(Error::Execution(Fault::Unknown))
    );
    let other = h.bind("alpha").unwrap();
    assert_eq!(
        h.invoke(&other, "ok", |_, _| Ok(())).unwrap(),
        "a1:alpha:ok:1"
    );
    assert_eq!(&resources.events()[3..], ["c1#1", "c1#2", "a1#1"]);
}

#[test]
fn revocation_fences_pending_plans_repeated_close_and_same_name_restart() {
    let mut h = host();
    let resources = Probe::default();
    resources.install(&mut h, "1");
    let handle = h.bind("lookup").unwrap();
    let (p, g) = plan(&h);
    h.revoke();
    h.revoke();
    assert!(h.composition().is_empty());
    assert!(matches!(h.bind("lookup"), Err(plugins::Error::Inactive)));
    assert_eq!(
        resources.events(),
        ["+a1", "+b1", "+c1", "-c1", "-b1", "-a1"]
    );
    assert_eq!(resources.live(), [false; 3]);
    assert_eq!(
        h.replace(p, g, |_, _| panic!(), |_, _| panic!()),
        Err(Error::Assembly(assembly::Error::Stale))
    );
    resources.install(&mut h, "2");
    assert_eq!(h.invoke(&handle, "ok", |_, _| panic!()), Err(Error::Stale));
    drop(h);
    assert_eq!(resources.live(), [false; 6]);
    assert_eq!(&resources.events()[9..], ["-c2", "-b2", "-a2"]);
}

#[test]
fn empty_replacement_requires_approval_and_then_unloads_the_entire_group() {
    let mut h = host();
    let resources = Probe::default();
    resources.install(&mut h, "1");
    let handle = h.bind("lookup").unwrap();
    let empty = h.prepare(vec![]).unwrap();
    assert_eq!(empty.replaced().len(), 3);
    assert_eq!(
        h.replace(empty, vec![], |_, _| Err(Reject::Product), |_, _| panic!()),
        Err(Error::Assembly(assembly::Error::Rejected(Reject::Product)))
    );
    assert_eq!(resources.live(), [true; 3]);
    let mut stages = vec![];
    let empty = h.prepare(vec![]).unwrap();
    h.replace(
        empty,
        vec![],
        |phase, items| {
            assert!(items.is_empty());
            stages.push(phase);
            Ok(())
        },
        |_, _| panic!(),
    )
    .unwrap();
    assert_eq!(stages, [Phase::Start, Phase::Commit]);
    assert_eq!(resources.live(), [false; 3]);
    assert_eq!(&resources.events()[3..], ["-c1", "-b1", "-a1"]);
    assert!(h.composition().is_empty());
    assert_eq!(h.invoke(&handle, "ok", |_, _| panic!()), Err(Error::Stale));
}

#[test]
fn identical_definitions_in_another_runtime_have_no_ambient_authority() {
    let (mut left, mut right) = (host(), host());
    let resources = Probe::default();
    resources.install(&mut left, "1");
    resources.install(&mut right, "2");
    let l = left.bind("lookup").unwrap();
    let r = right.bind("lookup").unwrap();
    let (p, g) = plan(&left);
    assert_eq!(
        right.replace(p, g, |_, _| panic!(), |_, _| panic!()),
        Err(Error::Assembly(assembly::Error::Stale))
    );
    assert_eq!(right.invoke(&l, "ok", |_, _| panic!()), Err(Error::Stale));
    left.revoke();
    assert_eq!(resources.live(), [false, false, false, true, true, true]);
    assert_eq!(
        right.invoke(&r, "ok", |_, _| Ok(())).unwrap(),
        "b2-a2:lookup:ok:1"
    );
}

#[test]
fn local_manifest_is_neither_a_grant_nor_a_live_file_reference() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("search.json");
    std::fs::write(&path, C).unwrap();
    let directory = Directory::open(root.path()).unwrap();
    let approved = directory.inspect("search.json").unwrap();
    let mut selected = items();
    selected[0] = directory.inspect("search.json").unwrap();
    let mut h = host();
    let p = h.prepare(selected).unwrap();
    let expected = items();
    assert!(matches!(
        p.grant(expected[0].source(), expected[0].revision(), &["read"]),
        Err(assembly::Error::Denied)
    ));
    let mut g = vec![
        p.grant(approved.source(), expected[0].revision(), &["read"])
            .unwrap(),
    ];
    for item in &expected[1..] {
        g.push(p.grant(item.source(), item.revision(), &["read"]).unwrap());
    }
    std::fs::remove_file(path).unwrap();
    let resources = Probe::default();
    h.replace(
        p,
        g,
        |_, _| Ok(()),
        |p, d| Ok(resources.activate(p, d, "1")),
    )
    .unwrap();
    let handle = h.bind("lookup").unwrap();
    assert_eq!(
        h.invoke(&handle, "x", |p, _| {
            assert_eq!(p.source(), approved.source());
            Ok(())
        })
        .unwrap(),
        "b1-a1:lookup:x:1"
    );
}

#[test]
fn changed_same_named_route_uses_the_new_source_operation_and_arguments() {
    let mut h = Runtime::<Entry>::new(&["read", "other"]).unwrap();
    let resources = Probe::default();
    resources.install(&mut h, "1");
    let original = h.bind("lookup").unwrap();
    let changed=br#"{"version":1,"id":"c","capabilities":[{"name":"lookup","operation":"other","description":"different"}]}"#;
    let reviewed = Candidate::builtin("fourth", changed).unwrap();
    let next = h
        .prepare(vec![Candidate::builtin("fourth", changed).unwrap()])
        .unwrap();
    assert!(matches!(
        next.grant(reviewed.source(), reviewed.revision(), &["read"]),
        Err(assembly::Error::Denied)
    ));
    let permit = next
        .grant(reviewed.source(), reviewed.revision(), &["other"])
        .unwrap();
    h.replace(
        next,
        vec![permit],
        |_, _| Ok(()),
        |candidate, deps| {
            assert_eq!(candidate.source(), reviewed.source());
            assert!(deps.is_empty());
            Ok(Entry {
                id: "new".into(),
                calls: 0,
                value: "new".into(),
                log: resources.log.clone(),
                _directory: tempfile::tempdir().unwrap(),
            })
        },
    )
    .unwrap();
    assert_eq!(resources.live(), [false; 3]);
    assert_eq!(h.composition().len(), 1);
    assert_eq!(h.invoke(&original, "x", |_, _| panic!()), Err(Error::Stale));
    assert!(matches!(h.bind("alpha"), Err(plugins::Error::Inactive)));
    let new = h.bind("lookup").unwrap();
    let result = h.invoke(&new, "x", |candidate, query| {
        assert_eq!(candidate.source(), reviewed.source());
        assert_eq!(candidate.revision(), reviewed.revision());
        assert_eq!(
            (query.name, query.operation, query.input),
            ("lookup", "other", "x")
        );
        Err(Reject::Product)
    });
    assert_eq!(result, Err(Error::Rejected(Reject::Product)));
    assert_eq!(
        resources.events(),
        ["+a1", "+b1", "+c1", "-c1", "-b1", "-a1"]
    );
    assert_eq!(
        h.invoke(&new, "x", |_, _| Ok(())).unwrap(),
        "new:lookup:x:1"
    );
}
