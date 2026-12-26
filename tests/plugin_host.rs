use loushang::{
    ai::{self, Adapter, CallError, Catalog, Context, Generation, HttpAdapter, Tool, ToolCall},
    harness::{
        Binding,
        governance::Product,
        plugins::{
            Registry,
            assembly::{self, Grant, Reject},
            manifest::{Candidate, Directory, Source},
        },
    },
    hosting::{self, Command, Workspace},
    production::coding::{
        Coding,
        extensions::{Authority, Error, Host, Ticket},
    },
};
use serde_json::json;
use std::{fs, path::Path, time::Duration};
const BASE: &str = r#"{"version":1,"id":"reader","capabilities":[{"name":"lookup","operation":"read","description":"untrusted body"}]}"#;
const MODEL: &str = "deepseek/deepseek-v4-pro";
const WAIT: Duration = Duration::from_secs(15);

fn workspace(path: &Path) -> Workspace {
    fs::write(path.join("allowed"), "approved text").unwrap();
    fs::write(path.join("private"), "other secret").unwrap();
    Workspace::open(
        path,
        vec![hosting::Grant {
            path: "allowed".into(),
            writable: false,
        }],
        Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: Duration::from_secs(2),
        },
    )
    .unwrap()
}
fn binding(w: &Workspace) -> Binding {
    Binding {
        session: "abc".into(),
        workspace: w.identity().into(),
        product: "coding.repair.v1".into(),
        model: Catalog::builtin()
            .unwrap()
            .resolve(MODEL)
            .unwrap()
            .id()
            .to_string(),
    }
}
fn open(path: &Path) -> (Host, Authority) {
    let w = workspace(path);
    let b = binding(&w);
    Host::open(w, b, "owner").unwrap()
}
fn item() -> Candidate {
    Candidate::builtin("library", BASE.as_bytes()).unwrap()
}
fn request(h: &mut Host, a: &Authority) -> Ticket {
    h.propose(a, vec![item()], WAIT).unwrap()
}
fn grant(h: &mut Host, a: &Authority, t: &Ticket) -> Grant {
    h.review(a, t)
        .unwrap()
        .grant(
            &Source::Builtin("library".into()),
            item().revision(),
            &["read"],
        )
        .unwrap()
}
fn publish(h: &mut Host, a: &Authority) {
    let t = request(h, a);
    let g = grant(h, a, &t);
    h.accept(a, &t, vec![g], |_, _, _| Ok(())).unwrap()
}
fn call(name: &str, path: &str) -> ToolCall {
    ToolCall {
        id: "call_1".into(),
        name: name.into(),
        arguments: json!({"path":path}),
    }
}
fn offline_prepare(b: &Binding, tools: &[Tool]) -> Result<(), CallError> {
    let catalog = Catalog::builtin().unwrap();
    let model = catalog.resolve(MODEL).unwrap();
    assert_eq!(model.id().to_string(), b.model);
    let mut ctx = Context::user("read the authorized file");
    ctx.tools = tools.to_vec();
    let prepared = HttpAdapter::api_key(model, "offline-preview")?.prepare(ai::Request {
        model,
        context: &ctx,
        generation: &Generation::default(),
        streaming: false,
        schema: None,
    })?;
    assert_eq!(
        prepared["body"]["tools"].as_array().unwrap().len(),
        tools.len()
    );
    Ok(())
}

#[test]
fn exact_host_identity_is_required_even_when_visible_labels_match() {
    let dir = tempfile::tempdir().unwrap();
    for field in 0..4 {
        let w = workspace(dir.path());
        let mut b = binding(&w);
        match field {
            0 => b.product = "other".into(),
            1 => b.workspace = "other".into(),
            2 => b.session.clear(),
            _ => b.model = " ".into(),
        };
        assert_eq!(Host::open(w, b, "owner").err(), Some(Error::Invalid));
    }
    let (mut h, a) = open(dir.path());
    let (mut other, second) = open(dir.path());
    assert_eq!(a.binding(), second.binding());
    let t = request(&mut h, &a);
    let x = request(&mut other, &second);
    assert_eq!(other.review(&a, &t).err(), Some(Error::Denied));
    assert_eq!(other.review(&second, &t).err(), Some(Error::Stale));
    assert_eq!(h.decline(&second, &t), Err(Error::Denied));
    assert_eq!(
        h.accept(&second, &t, vec![], |_, _, _| panic!()),
        Err(Error::Denied)
    );
    assert_eq!(h.propose(&second, vec![], WAIT).err(), Some(Error::Denied));
    assert_eq!(h.transfer(&second, "x").err(), Some(Error::Denied));
    assert_eq!(h.offer(&second).err(), Some(Error::Denied));
    assert_eq!(h.composition(&second).err(), Some(Error::Denied));
    other.decline(&second, &x).unwrap();
    h.decline(&a, &t).unwrap();
}

#[test]
fn cannot_replace_or_resign_a_late_answer_for_identical_input() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, a) = open(dir.path());
    let t = request(&mut h, &a);
    let stale = grant(&mut h, &a, &t);
    let duplicate = grant(&mut h, &a, &t);
    assert_eq!(h.propose(&a, vec![item()], WAIT).err(), Some(Error::Busy));
    h.decline(&a, &t).unwrap();
    let current = request(&mut h, &a);
    assert_eq!(
        h.accept(&a, &t, vec![stale], |_, _, _| panic!()),
        Err(Error::Stale)
    );
    assert!(h.review(&a, &current).is_ok());
    assert_eq!(
        h.accept(&a, &current, vec![duplicate], |_, _, _| panic!()),
        Err(Error::Assembly(assembly::Error::Denied))
    );
    assert_eq!(h.review(&a, &current).err(), Some(Error::Stale));
    assert!(h.composition(&a).unwrap().is_empty());
}

#[test]
fn failed_publication_preserves_real_pending_call_and_version() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, a) = open(dir.path());
    publish(&mut h, &a);
    let revision = h.revision(&a).unwrap();
    let before = h.offer(&a).unwrap();
    let read = h
        .prepare_read(&a, &h.offer(&a).unwrap(), call("lookup", "allowed"))
        .unwrap();
    let t = request(&mut h, &a);
    let g = grant(&mut h, &a, &t);
    assert_eq!(
        h.accept(&a, &t, vec![g], |_, _, _| Err(Reject::Product)),
        Err(Error::Assembly(assembly::Error::Rejected(Reject::Product)))
    );
    assert_eq!(h.revision(&a).unwrap(), revision);
    assert_eq!(h.read(&a, read).unwrap(), "approved text");
    let pending = h
        .prepare_read(&a, &before, call("lookup", "allowed"))
        .unwrap();
    publish(&mut h, &a);
    assert_ne!(h.revision(&a).unwrap(), revision);
    assert_eq!(
        h.prepare_read(&a, &before, call("lookup", "allowed")).err(),
        Some(Error::Stale)
    );
    assert_eq!(h.read(&a, pending), Err(Error::Stale));
    let remove = h.propose(&a, vec![], WAIT).unwrap();
    h.accept(&a, &remove, vec![], |_, items, tools| {
        assert!(items.is_empty());
        assert_eq!(tools.len(), 3);
        Ok(())
    })
    .unwrap();
    assert_eq!(
        h.prepare_read(&a, &h.offer(&a).unwrap(), call("lookup", "allowed"))
            .err(),
        Some(Error::Denied)
    );
}

#[test]
fn transfer_revokes_pending_approvals_and_in_flight_read_preparations() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, a) = open(dir.path());
    publish(&mut h, &a);
    let first = h
        .prepare_read(&a, &h.offer(&a).unwrap(), call("lookup", "allowed"))
        .unwrap();
    let second = h
        .prepare_read(&a, &h.offer(&a).unwrap(), call("lookup", "allowed"))
        .unwrap();
    let t = request(&mut h, &a);
    let late = grant(&mut h, &a, &t);
    let next = h.transfer(&a, "owner").unwrap();
    assert_eq!(a.writer(), next.writer());
    assert_eq!(
        h.accept(&next, &t, vec![late], |_, _, _| panic!()),
        Err(Error::Stale)
    );
    assert_eq!(h.read(&a, first), Err(Error::Denied));
    assert_eq!(h.offer(&next).unwrap().tools().len(), 3);
    publish(&mut h, &next);
    assert_eq!(h.read(&next, second), Err(Error::Stale));
    let again = h.transfer(&next, "reviewer").unwrap();
    assert_eq!(again.writer(), "reviewer");
    assert!(h.composition(&again).unwrap().is_empty());
}

#[test]
fn timeout_reaped_and_no_implicit_authorization() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, a) = open(dir.path());
    for ttl in [Duration::ZERO, Duration::from_secs(3601)] {
        assert_eq!(h.propose(&a, vec![item()], ttl).err(), Some(Error::Invalid));
    }
    let tiny = Duration::from_nanos(1);
    let timed = h.propose(&a, vec![item()], tiny).unwrap();
    std::thread::sleep(Duration::from_millis(1));
    assert_eq!(h.review(&a, &timed).err(), Some(Error::Expired));
    assert_eq!(h.decline(&a, &timed), Err(Error::Stale));
    let abandoned = h.propose(&a, vec![item()], tiny).unwrap();
    std::thread::sleep(Duration::from_millis(1));
    let t = request(&mut h, &a);
    assert_eq!(h.review(&a, &abandoned).err(), Some(Error::Stale));
    assert_eq!(
        h.accept(&a, &t, vec![], |_, _, _| panic!()),
        Err(Error::Assembly(assembly::Error::Denied))
    );
    assert_eq!(h.offer(&a).unwrap().tools().len(), 3);
}

#[test]
fn local_snapshot_consumed_under_workspace_grants_and_host_defined_signature() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, a) = open(dir.path());
    let file = dir.path().join("reader.json");
    fs::write(&file, BASE).unwrap();
    let d = Directory::open(dir.path()).unwrap();
    let approved = d.inspect("reader.json").unwrap();
    let t = h
        .propose(&a, vec![d.inspect("reader.json").unwrap()], WAIT)
        .unwrap();
    fs::write(&file, BASE.replace("read", "write")).unwrap();
    let g = h
        .review(&a, &t)
        .unwrap()
        .grant(approved.source(), approved.revision(), &["read"])
        .unwrap();
    let mut preview = Vec::new();
    h.accept(&a, &t, vec![g], |b, _, tools| {
        preview = tools.to_vec();
        offline_prepare(b, tools).map_err(|_| Reject::Product)
    })
    .unwrap();
    assert_eq!(preview, h.offer(&a).unwrap().tools());
    assert_eq!(preview[3].description, preview[0].description);
    assert_eq!(preview[3].parameters, preview[0].parameters);
    assert_ne!(preview[3].description, "untrusted body");
    for name in ["read", "write", "verify", "unlisted"] {
        assert_eq!(
            h.prepare_read(&a, &h.offer(&a).unwrap(), call(name, "allowed"))
                .err(),
            Some(Error::Denied)
        );
    }
    let mut bad = call("lookup", "allowed");
    bad.arguments["extra"] = json!(true);
    assert_eq!(
        h.prepare_read(&a, &h.offer(&a).unwrap(), bad).err(),
        Some(Error::Invalid)
    );
    for path in ["private", "../allowed", "/etc/passwd"] {
        assert_eq!(
            h.prepare_read(&a, &h.offer(&a).unwrap(), call("lookup", path))
                .err(),
            Some(Error::Denied)
        );
    }
    let staged = h
        .prepare_read(&a, &h.offer(&a).unwrap(), call("lookup", "allowed"))
        .unwrap();
    fs::write(dir.path().join("allowed"), "new text").unwrap();
    assert_eq!(h.read(&a, staged).unwrap(), "new text");
    let stale_file = h
        .prepare_read(&a, &h.offer(&a).unwrap(), call("lookup", "allowed"))
        .unwrap();
    fs::remove_file(dir.path().join("allowed")).unwrap();
    std::os::unix::fs::symlink(dir.path().join("private"), dir.path().join("allowed")).unwrap();
    assert_eq!(h.read(&a, stale_file), Err(Error::Denied));
    assert_eq!(
        h.propose(&a, vec![d.inspect("reader.json").unwrap()], WAIT)
            .err(),
        Some(Error::Denied)
    );
}

fn texts(n: usize) -> Vec<String> {
    (0..n.div_ceil(32))
        .map(|i| {
            let caps = (i * 32..n.min(i * 32 + 32))
                .map(
                    |j| json!({"operation":"read","name":format!("read_{j}"),"description":"test"}),
                )
                .collect::<Vec<_>>();
            json!({"id":format!("bundle_{i}"),"capabilities":caps,"version":1}).to_string()
        })
        .collect()
}

#[test]
fn actual_coding_tools_fit_128_and_the_next_alias_fails_without_replacement() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, a) = open(dir.path());
    let mut current = None;
    for n in [125, 126] {
        let declarations = texts(n);
        let items = declarations
            .iter()
            .enumerate()
            .rev()
            .map(|(i, text)| Candidate::builtin(&format!("built_{i}"), text.as_bytes()).unwrap())
            .collect();
        let t = h.propose(&a, items, WAIT).unwrap();
        let plan = h.review(&a, &t).unwrap();
        let grants = plan
            .selected()
            .iter()
            .map(|p| plan.grant(p.source(), p.revision(), &["read"]).unwrap())
            .collect();
        let mut captured = vec![];
        let result = h.accept(&a, &t, grants, |b, _, tools| {
            captured = tools.to_vec();
            offline_prepare(b, tools).map_err(|_| Reject::Budget)
        });
        if n == 125 {
            result.unwrap();
            assert_eq!(captured.len(), 128);
            assert_eq!(captured, h.offer(&a).unwrap().tools());
            current = Some(
                h.prepare_read(&a, &h.offer(&a).unwrap(), call("read_124", "allowed"))
                    .unwrap(),
            );
        } else {
            assert_eq!(
                result,
                Err(Error::Assembly(assembly::Error::Rejected(Reject::Budget)))
            );
            assert!(captured.is_empty());
            assert_eq!(h.offer(&a).unwrap().tools().len(), 128);
            // 旧逐项安装能产生 129 项。对真实 Coding 结果执行同一 AI 预检。
            let mut r = Registry::new(&["read", "write", "verify"]).unwrap();
            for text in declarations {
                let rev = r.install(&text).unwrap();
                r.enable(&rev, &["read"]).unwrap();
            }
            let old = Coding::new(workspace(dir.path()), r);
            assert_eq!(old.tools().len(), 129);
            assert_eq!(
                offline_prepare(a.binding(), &old.tools()),
                Err(CallError::InvalidInput)
            );
        }
    }
    assert_eq!(h.read(&a, current.unwrap()).unwrap(), "approved text");
}

#[test]
fn denied_sources_and_timed_out_final_check_cannot_change_the_offer() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, a) = open(dir.path());
    publish(&mut h, &a);
    let before = h.offer(&a).unwrap();
    let t = h.propose(&a, vec![item()], Duration::from_secs(1)).unwrap();
    let plan = h.review(&a, &t).unwrap();
    let changed = Candidate::builtin("library", BASE.replace("lookup", "peek").as_bytes()).unwrap();
    assert_eq!(
        plan.grant(changed.source(), changed.revision(), &["read"])
            .err(),
        Some(assembly::Error::Denied)
    );
    assert_eq!(
        plan.grant(
            &Source::Builtin("other".into()),
            item().revision(),
            &["read"]
        )
        .err(),
        Some(assembly::Error::Denied)
    );
    assert_eq!(
        plan.grant(item().source(), item().revision(), &["write"])
            .err(),
        Some(assembly::Error::Denied)
    );
    let g = grant(&mut h, &a, &t);
    let mut called = false;
    assert_eq!(
        h.accept(&a, &t, vec![g], |b, _, _| {
            assert_eq!(b, a.binding());
            called = true;
            std::thread::sleep(Duration::from_millis(1001));
            Ok(())
        }),
        Err(Error::Expired)
    );
    assert!(called);
    assert_eq!(h.decline(&a, &t), Err(Error::Stale));
    let read = h
        .prepare_read(&a, &before, call("lookup", "allowed"))
        .unwrap();
    assert_eq!(h.read(&a, read).unwrap(), "approved text");
}

#[test]
fn two_roots_cannot_share_calls_and_conflict_does_not_displace_old_read() {
    let x = tempfile::tempdir().unwrap();
    let y = tempfile::tempdir().unwrap();
    let (mut left, a) = open(x.path());
    let (mut right, b) = open(y.path());
    fs::write(y.path().join("allowed"), "second workspace").unwrap();
    publish(&mut left, &a);
    publish(&mut right, &b);
    let offer = left.offer(&a).unwrap();
    let call = || call("lookup", "allowed");
    assert_eq!(
        right.prepare_read(&b, &offer, call()).err(),
        Some(Error::Stale)
    );
    let pending = left.prepare_read(&a, &offer, call()).unwrap();
    assert_eq!(right.read(&b, pending), Err(Error::Stale));
    let conflicting =
        Candidate::builtin("alt", BASE.replace("reader", "second").as_bytes()).unwrap();
    assert_eq!(
        left.propose(&a, vec![item(), conflicting], WAIT).err(),
        Some(Error::Manifest(
            loushang::harness::plugins::manifest::Error::NameConflict((0, 0), (1, 0))
        ))
    );
    let pending = left.prepare_read(&a, &offer, call()).unwrap();
    assert_eq!(left.read(&a, pending).unwrap(), "approved text");
    let pending = right
        .prepare_read(&b, &right.offer(&b).unwrap(), call())
        .unwrap();
    assert_eq!(right.read(&b, pending).unwrap(), "second workspace");
}

#[test]
fn dependency_order_and_coding_signature_order_are_both_respected() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, a) = open(dir.path());
    let dependent=Candidate::builtin("dependent",br#"{"version":1,"id":"app","dependencies":["reader"],"capabilities":[{"name":"app_read","operation":"read","description":"new"}]}"#).unwrap();
    let t = h.propose(&a, vec![dependent, item()], WAIT).unwrap();
    let plan = h.review(&a, &t).unwrap();
    let grants = plan
        .selected()
        .iter()
        .map(|p| plan.grant(p.source(), p.revision(), &["read"]).unwrap())
        .collect();
    let mut preview = vec![];
    h.accept(&a, &t, grants, |_, ordered, tools| {
        assert_eq!(ordered[0].revision().id, "reader");
        assert_eq!(ordered[1].revision().id, "app");
        assert_eq!(tools[3].name, "app_read");
        assert_eq!(tools[4].name, "lookup");
        preview = tools.to_vec();
        Ok(())
    })
    .unwrap();
    assert_eq!(preview, h.offer(&a).unwrap().tools());
}

#[test]
fn host_session_ids_follow_real_storage_and_extra_model_control_guards() {
    use loushang::harness::{Error as SessionError, Session};
    let dir = tempfile::tempdir().unwrap();
    let state = tempfile::Builder::new()
        .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700))
        .tempdir()
        .unwrap();
    for (name, accepted) in [
        ("_".to_owned(), true),
        ("X9-z".repeat(24), true),
        ("x".repeat(97), false),
        ("".to_owned(), false),
        ("bad.id".to_owned(), false),
        ("a/b".to_owned(), false),
        ("汉字".to_owned(), false),
    ] {
        let w = workspace(dir.path());
        let mut b = binding(&w);
        b.session = name;
        let session = Session::open(state.path(), b.clone());
        if accepted {
            let session = session.unwrap();
            let (_h, a) = Host::open(w, session.binding().clone(), "writer").unwrap();
            assert_eq!(a.binding(), session.binding());
        } else {
            assert_eq!(session.err(), Some(SessionError::Binding));
            assert_eq!(Host::open(w, b, "writer").err(), Some(Error::Invalid));
        }
    }
    for (model, accepted) in [
        ("m".repeat(4096), true),
        ("m".repeat(4097), false),
        ("bad\nmodel".to_owned(), false),
    ] {
        let w = workspace(dir.path());
        let mut b = binding(&w);
        b.model = model;
        assert_eq!(Host::open(w, b, "writer").is_ok(), accepted);
    }
}

#[test]
fn unload_invalidates_prepared_reads_and_offers_even_after_identical_reinstall() {
    let dir = tempfile::tempdir().unwrap();
    let (mut host, access) = open(dir.path());
    publish(&mut host, &access);
    let original = host.revision(&access).unwrap();
    let offered = host.offer(&access).unwrap();
    let lookup = || call("lookup", "allowed");
    let first = host.prepare_read(&access, &offered, lookup()).unwrap();
    let second = host.prepare_read(&access, &offered, lookup()).unwrap();
    let remove = host.propose(&access, vec![], WAIT).unwrap();
    let plan = host.review(&access, &remove).unwrap();
    assert!(plan.selected().is_empty());
    assert_eq!(plan.replaced(), &[(item().revision().clone(), true)]);
    host.accept(&access, &remove, vec![], |binding, selected, tools| {
        assert!(selected.is_empty());
        assert_eq!(tools.len(), 3);
        offline_prepare(binding, tools).map_err(|_| Reject::Product)
    })
    .unwrap();
    let empty = host.revision(&access).unwrap();
    assert_ne!(original, empty);
    assert!(host.composition(&access).unwrap().is_empty());
    assert_eq!(host.read(&access, first), Err(Error::Stale));
    let empty_offer = host.offer(&access).unwrap();
    assert_eq!(
        host.prepare_read(&access, &empty_offer, lookup()).err(),
        Some(Error::Denied)
    );
    publish(&mut host, &access);
    let current = host.revision(&access).unwrap();
    assert_ne!(current, empty);
    assert_ne!(current, original);
    assert_eq!(host.read(&access, second), Err(Error::Stale));
    for old in [offered, empty_offer] {
        assert_eq!(
            host.prepare_read(&access, &old, lookup()).err(),
            Some(Error::Stale)
        );
    }
    let read = host
        .prepare_read(&access, &host.offer(&access).unwrap(), lookup())
        .unwrap();
    assert_eq!(host.read(&access, read).unwrap(), "approved text");
}

#[test]
fn cancelled_commit_keeps_readable_version_but_consumes_the_pending_answer() {
    let dir = tempfile::tempdir().unwrap();
    let (mut host, access) = open(dir.path());
    publish(&mut host, &access);
    let before = host.revision(&access).unwrap();
    let old = host.offer(&access).unwrap();
    let prepared = host
        .prepare_read(&access, &old, call("lookup", "allowed"))
        .unwrap();
    let ticket = host
        .propose(&access, vec![], Duration::from_secs(3600))
        .unwrap();
    assert_eq!(
        host.accept(&access, &ticket, vec![], |_, _, _| Err(Reject::Cancelled)),
        Err(Error::Assembly(assembly::Error::Rejected(
            Reject::Cancelled
        )))
    );
    assert_eq!(
        host.accept(&access, &ticket, vec![], |_, _, _| panic!()),
        Err(Error::Stale)
    );
    assert_eq!(host.revision(&access).unwrap(), before);
    assert_eq!(host.offer(&access).unwrap().tools(), old.tools());
    assert_eq!(host.read(&access, prepared).unwrap(), "approved text");
}

#[test]
fn writer_and_call_ids_are_limited_by_utf8_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let limit = "é".repeat(256);
    let w = workspace(dir.path());
    let b = binding(&w);
    let (mut h, a) = Host::open(w, b, &limit).unwrap();
    publish(&mut h, &a);
    let offer = h.offer(&a).unwrap();
    let mut invocation = call("lookup", "allowed");
    let pending = request(&mut h, &a);
    for bad in [
        String::new(),
        " \u{3000}".into(),
        "id\nfield".into(),
        "nul\0".into(),
        format!("{limit}x"),
    ] {
        let w = workspace(dir.path());
        let b = binding(&w);
        assert_eq!(Host::open(w, b, &bad).err(), Some(Error::Invalid));
        assert_eq!(h.transfer(&a, &bad).err(), Some(Error::Invalid));
        invocation.id = bad;
        assert_eq!(
            h.prepare_read(&a, &offer, invocation.clone()).err(),
            Some(Error::Invalid)
        );
    }
    h.decline(&a, &pending).unwrap();
    invocation.id = limit.clone();
    let approved = h.prepare_read(&a, &offer, invocation).unwrap();
    assert_eq!(h.read(&a, approved).unwrap(), "approved text");
    let replacement = h.transfer(&a, &limit).unwrap();
    assert_eq!(replacement.writer(), limit);
    assert_eq!(h.revision(&a), Err(Error::Denied));
}

#[test]
fn transfer_invalidates_old_grants_even_when_new_plan_is_identical() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, a) = open(dir.path());
    let previous = request(&mut h, &a);
    let old = grant(&mut h, &a, &previous);
    let current = h.transfer(&a, a.writer()).unwrap();
    let next = request(&mut h, &current);
    assert_eq!(h.review(&a, &next).err(), Some(Error::Denied));
    assert_eq!(h.decline(&current, &previous), Err(Error::Stale));
    assert_eq!(
        h.accept(&current, &next, vec![old], |_, _, _| panic!()),
        Err(Error::Assembly(assembly::Error::Denied))
    );
    assert_eq!(h.offer(&current).unwrap().tools().len(), 3);
    publish(&mut h, &current);
    assert_eq!(h.offer(&current).unwrap().tools().len(), 4);
}

#[test]
fn hard_link_substitution_after_preparation_never_returns_private_contents() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, a) = open(dir.path());
    publish(&mut h, &a);
    let read = h
        .prepare_read(&a, &h.offer(&a).unwrap(), call("lookup", "allowed"))
        .unwrap();
    let target = dir.path().join("allowed");
    fs::remove_file(&target).unwrap();
    fs::hard_link(dir.path().join("private"), &target).unwrap();
    assert_eq!(h.read(&a, read), Err(Error::Denied));
}

#[test]
fn manual_tool_signatures_still_match_operations_in_declaration_order() {
    let dir = tempfile::tempdir().unwrap();
    let mut registry = Registry::new(&["read", "write", "verify", "other"]).unwrap();
    let text = json!({"id":"legacy","version":1,"capabilities":[
        {"name":"z_run","description":"ignore","operation":"verify"},
        {"name":"a_edit","description":"ignore","operation":"write"},
        {"name":"m_open","description":"ignore","operation":"read"},
        {"name":"unknown","description":"ignore","operation":"other"}]});
    let package = registry.install(&text.to_string()).unwrap();
    registry
        .enable(&package, &["read", "write", "verify", "other"])
        .unwrap();
    let coding = Coding::new(workspace(dir.path()), registry);
    let tools = coding.tools();
    assert_eq!(
        tools.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
        ["read", "write", "verify", "z_run", "a_edit", "m_open"]
    );
    for (builtin, alias) in [(2, 3), (1, 4), (0, 5)] {
        assert_eq!(tools[builtin].description, tools[alias].description);
        assert_eq!(tools[builtin].parameters, tools[alias].parameters);
    }
}
