//! PL03 装配边界。每项用外部观察记录实际构造和清理过程。
use loushang::harness::plugins::{
    assembly::{self, Grant, Plan, Reject},
    instances::{Error, Fault, Instance, Phase, Request, Runtime},
    manifest::{self, Candidate},
};
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
};

type Log = Rc<RefCell<Vec<String>>>;

struct Node {
    id: String,
    _live: Rc<()>,
    parents: Vec<Weak<()>>,
    log: Log,
}
impl Instance for Node {
    type Data = str;

    fn data(&self) -> &str {
        &self.id
    }

    fn invoke(&mut self, _: Request<'_>) -> Result<String, Fault> {
        Ok(self.id.clone())
    }
}
impl Drop for Node {
    fn drop(&mut self) {
        let intact = self.parents.iter().all(|parent| parent.upgrade().is_some());
        self.log.borrow_mut().push(format!("-{}:{intact}", self.id));
    }
}

fn package(id: &str, parents: &[&str]) -> Candidate {
    let document = serde_json::json!({
        "version":1, "id":id, "dependencies":parents,
        "capabilities":[{"name":format!("get_{id}"),"operation":"read","description":"query"}]
    });
    Candidate::builtin(id, document.to_string().as_bytes()).unwrap()
}

fn setup(host: &Runtime<Node>, nodes: &[(&str, &[&str])]) -> (Plan, Vec<Grant>) {
    let plan = host
        .prepare(
            nodes
                .iter()
                .map(|(id, parents)| package(id, parents))
                .collect(),
        )
        .unwrap();
    let grants = nodes
        .iter()
        .map(|(id, parents)| {
            let approved = package(id, parents);
            plan.grant(approved.source(), approved.revision(), &["read"])
                .unwrap()
        })
        .collect();
    (plan, grants)
}

// 输入、激活和末端依赖各有不同顺序。b 位于原下标 3、构造下标 1。
const DIAMOND: &[(&str, &[&str])] = &[("d", &["c", "b"]), ("c", &["a"]), ("a", &[]), ("b", &["a"])];

fn diamond(host: &mut Runtime<Node>, log: &Log, fail: Option<&str>) -> Result<(), Error> {
    let (plan, grants) = setup(host, DIAMOND);
    // 只在测试探针中持有弱引用。依赖导出的是普通只读字符串。
    let mut lifetimes = std::collections::BTreeMap::new();
    host.replace(
        plan,
        grants,
        |_, _| Ok(()),
        |candidate, deps| {
            let id = candidate.revision().id.clone();
            let expected = DIAMOND.iter().find(|(name, _)| *name == id).unwrap().1;
            assert_eq!(deps.iter().map(|d| d.data).collect::<Vec<_>>(), expected);
            assert_eq!(
                deps.iter()
                    .map(|d| d.candidate.revision().id.as_str())
                    .collect::<Vec<_>>(),
                expected
            );
            log.borrow_mut().push(format!("+{id}"));
            if fail == Some(id.as_str()) {
                return Err(Fault::Unavailable);
            }
            let live = Rc::new(());
            assert!(lifetimes.insert(id.clone(), Rc::downgrade(&live)).is_none());
            let parents = expected
                .iter()
                .map(|&name| lifetimes[name].clone())
                .collect();
            Ok(Node {
                id,
                _live: live,
                parents,
                log: log.clone(),
            })
        },
    )
}

#[test]
fn shared_root_is_created_once_and_outlives_both_consumers_on_failure_and_close() {
    let mut host = Runtime::new(&["read"]).unwrap();
    let log = Log::default();
    diamond(&mut host, &log, None).unwrap();
    assert_eq!(log.take(), ["+a", "+b", "+c", "+d"]);
    assert_eq!(
        diamond(&mut host, &log, Some("d")),
        Err(Error::Activation {
            index: 0,
            fault: Fault::Unavailable
        })
    );
    assert_eq!(
        log.take(),
        ["+a", "+b", "+c", "+d", "-c:true", "-b:true", "-a:true"]
    );
    drop(host);
    assert_eq!(log.take(), ["-d:true", "-c:true", "-b:true", "-a:true"]);
}

#[test]
fn mid_graph_failure_uses_original_nonzero_index_and_stops_construction() {
    let mut host = Runtime::new(&["read"]).unwrap();
    let log = Log::default();
    diamond(&mut host, &log, None).unwrap();
    let old = host.bind("get_d").unwrap();
    log.take();
    assert_eq!(
        diamond(&mut host, &log, Some("b")),
        Err(Error::Activation {
            index: 3,
            fault: Fault::Unavailable
        })
    );
    assert_eq!(log.take(), ["+a", "+b", "-a:true"]);
    assert_eq!(host.invoke(&old, "", |_, _| Ok(())).unwrap(), "d");
}

#[test]
fn maximum_chain_is_built_from_root_and_revoked_from_leaf() {
    let mut host = Runtime::new(&["read"]).unwrap();
    let log = Log::default();
    let names: Vec<_> = (0..64).map(|n| format!("n{n}")).collect();
    let parents: Vec<_> = (0..64usize)
        .map(|n| {
            n.checked_sub(1)
                .map(|i| names[i].as_str())
                .into_iter()
                .collect::<Vec<_>>()
        })
        .collect();
    let inputs: Vec<_> = names
        .iter()
        .zip(&parents)
        .map(|(name, p)| (name.as_str(), p.as_slice()))
        .rev()
        .collect();
    let (p, g) = setup(&host, &inputs);
    let mut count = 0;
    host.replace(
        p,
        g,
        |_, _| Ok(()),
        |item, deps| {
            assert_eq!(item.revision().id, names[count]);
            assert_eq!(
                deps.iter().map(|d| d.data).collect::<Vec<_>>(),
                parents[count]
            );
            count += 1;
            Ok(Node {
                id: item.revision().id.clone(),
                _live: Rc::new(()),
                parents: vec![],
                log: log.clone(),
            })
        },
    )
    .unwrap();
    assert_eq!(count, 64);
    host.revoke();
    assert_eq!(
        log.take(),
        names
            .iter()
            .rev()
            .map(|n| format!("-{n}:true"))
            .collect::<Vec<_>>()
    );
}

#[test]
fn zero_contribution_package_cannot_stand_in_for_an_approved_empty_group() {
    let raw = br#"{"version":1,"id":"none","capabilities":[]}"#;
    assert!(matches!(
        Candidate::builtin("none", raw),
        Err(manifest::Error::Schema)
    ));
}

#[test]
fn host_rechecks_factory_version_and_peak_budget_before_starting() {
    let mut host = Runtime::new(&["read"]).unwrap();
    let log = Log::default();
    diamond(&mut host, &log, None).unwrap();
    let old = host.bind("get_d").unwrap();
    let live_count = host.composition().len();
    let approved_factory = 1;
    for (current_factory, budget, expected) in [(2, 8, Reject::Product), (1, 7, Reject::Budget)] {
        let (p, g) = setup(&host, DIAMOND);
        let result = host.replace(
            p,
            g,
            |phase, ordered| {
                assert_eq!(phase, Phase::Start);
                if approved_factory != current_factory {
                    return Err(Reject::Product);
                }
                if live_count + ordered.len() > budget {
                    return Err(Reject::Budget);
                }
                Ok(())
            },
            |_, _| panic!(),
        );
        assert_eq!(
            result,
            Err(Error::Assembly(assembly::Error::Rejected(expected)))
        );
        assert_eq!(host.invoke(&old, "", |_, _| Ok(())).unwrap(), "d");
    }
    assert_eq!(log.take(), ["+a", "+b", "+c", "+d"]);
}
