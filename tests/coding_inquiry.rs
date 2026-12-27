use loushang::{
    ai::ToolCall,
    harness::{
        governance::{Product, Request},
        plugins::Registry,
    },
    hosting::{
        Cancellation, Error, Grant, WorkspaceRoots,
        discovery::{Found, Report},
    },
    production::coding::{
        project::{Inquiry, Project},
        study::Window,
    },
};
use serde_json::{Value, json};
use std::{fs, os::unix::fs::DirBuilderExt, sync::Arc};

const SCAN: usize = 16 * 1024 * 1024;
const FILE: usize = 256 * 1024;

struct Repo {
    root: tempfile::TempDir,
    roots: WorkspaceRoots,
    task: Project,
    stop: Cancellation,
}
impl Repo {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("repo");
        let private = root.path().join("private");
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::DirBuilder::new().mode(0o700).create(&private).unwrap();
        fs::write(dir.join("src/a.rs"), "PRIVATE\nE_ZERO\n").unwrap();
        fs::write(dir.join("info.rs"), "E_ZERO reference").unwrap();
        let roots = WorkspaceRoots::open(dir, private, &[]).unwrap();
        let task = Project::open(&roots, "定位错误").unwrap();
        Self {
            root,
            roots,
            task,
            stop: Cancellation::new(),
        }
    }
    fn open(&self, bytes: usize) -> Inquiry<'_> {
        self.task
            .inquiry("src", &["rs"], &self.stop, bytes)
            .unwrap()
    }
}
fn call(p: &dyn Product, name: &str, args: Value, code: &str) -> Value {
    let Request::Observed(result) = p.inspect(&ToolCall {
        id: "try".into(),
        name: name.into(),
        arguments: args,
    }) else {
        panic!("unexpected effect")
    };
    assert_eq!(result.failed, !code.is_empty(), "{}", result.content);
    assert!(!result.content.contains("PRIVATE"));
    if name == "peek" && code.is_empty() {
        return Value::String(result.content);
    }
    let data: Value = serde_json::from_str(&result.content).unwrap();
    if result.failed {
        assert_eq!(data["code"], code);
    }
    data
}
fn grep(p: &dyn Product, code: &str) -> Value {
    call(p, "grep", json!({"term":"E_ZERO","cursor":""}), code)
}
fn accepted(q: &mut Inquiry<'_>) -> Arc<Report> {
    let page = grep(&q.locate().unwrap(), "");
    assert_eq!(page["rows"], json!([{"path":"src/a.rs","line":2,"byte":8}]));
    let id = page["id"].as_str().unwrap();
    assert!(matches!(q.accept("wrong"), Err(Error::Conflict)));
    let report = q.accept(id).unwrap();
    assert!(matches!(q.accept(id), Err(Error::Conflict)));
    report
}
fn authorize<'a>(q: &Inquiry<'_>, f: &'a Found) -> Window<'a> {
    let part = q.preview(f, 2..=2).unwrap();
    assert_eq!(part.text(), "E_ZERO\n");
    Window {
        file: f,
        lines: 2..=2,
        digest: part.digest(),
    }
}
fn args(p: &dyn Product) -> Value {
    let prompt = p.instructions();
    let list: Value = serde_json::from_str(prompt.lines().last().unwrap()).unwrap();
    json!({"path":list[0]["path"],"start":2,"end":2,"version":list[0]["version"]})
}
#[test]
fn combined_uses_one_allowance_across_authorization_and_rebuild() {
    let repo = Repo::new();
    let mut q = repo.open(SCAN + 3 * FILE);
    let report = accepted(&mut q);
    let windows = [authorize(&q, &report.files()[0])];
    assert_eq!(q.remaining(), 2 * FILE);
    {
        let p = q.select(&windows, None).unwrap();
        assert_eq!(call(&p, "read_lines", args(&p), "")["text"], "E_ZERO\n");
        call(&p, "read_lines", args(&p), "read_limit");
        grep(&p, "read_limit");
        assert_eq!(
            call(&p, "ls", json!({"term":"src","cursor":""}), "")["rows"][0]["path"],
            "src/a.rs"
        );
    }
    assert_eq!(q.remaining(), 0);
    assert!(matches!(q.select(&windows, None), Err(Error::Limit)));
    assert!(matches!(
        q.preview(&report.files()[0], 2..=2),
        Err(Error::Limit)
    ));
}
#[test]
fn old_ticket_and_report_never_reauthorize() {
    let repo = Repo::new();
    let mut q = repo.open(4 * SCAN);
    let report = accepted(&mut q);
    let windows = [authorize(&q, &report.files()[0])];
    let old = {
        let p = q.select(&windows, None).unwrap();
        (p.revision(), args(&p))
    };
    let page = {
        let p = q.select(&windows, None).unwrap();
        assert_ne!(p.revision(), old.0);
        call(&p, "read_lines", old.1, "version");
        let mut wrong = args(&p);
        wrong["start"] = json!(1);
        call(&p, "read_lines", wrong, "range");
        grep(&p, "")
    };
    let fresh = q.accept(page["id"].as_str().unwrap()).unwrap();
    assert!(matches!(q.select(&windows, None), Err(Error::Conflict)));
    assert!(matches!(
        q.preview(&report.files()[0], 2..=2),
        Err(Error::Conflict)
    ));
    let new = authorize(&q, &fresh.files()[0]);
    assert!(matches!(
        repo.open(SCAN).select(&[new], None),
        Err(Error::Conflict)
    ));
}
#[test]
fn no_credit_for_aborted_or_stale_reads() {
    let repo = Repo::new();
    let mut q = repo.open(SCAN + 4 * FILE - 1);
    let report = accepted(&mut q);
    let windows = [authorize(&q, &report.files()[0])];
    {
        let p = q.select(&windows, None).unwrap();
        fs::write(repo.root.path().join("repo/src/a.rs"), "changed\nE_ZERO\n").unwrap();
        call(&p, "read_lines", args(&p), "stale");
    }
    assert_eq!(q.remaining(), FILE - 1);
    assert!(matches!(q.select(&windows, None), Err(Error::Limit)));
}
fn registry(names: &[String]) -> Registry {
    let mut plugins = Registry::new(&["read"]).unwrap();
    for (i, chunk) in names.chunks(32).enumerate() {
        let caps: Vec<_> = chunk
            .iter()
            .map(|n| json!({"name":n,"description":"read","operation":"read"}))
            .collect();
        let rev = plugins
            .install(
                &json!({"version":1,"id":format!("group_{i}"),"capabilities":caps}).to_string(),
            )
            .unwrap();
        plugins.enable(&rev, &["read"]).unwrap();
    }
    plugins
}
fn grant(path: &str) -> Grant {
    Grant {
        path: path.into(),
        writable: false,
    }
}
#[test]
fn read_alias_and_whole_grant_are_separate_from_windows() {
    let repo = Repo::new();
    let mut q = repo.open(SCAN + 9 * FILE + 4);
    let report = accepted(&mut q);
    let windows = [authorize(&q, &report.files()[0])];
    let grants = [grant("info.rs")];
    let plugins = registry(&["peek".into()]);
    {
        let p = q.select(&windows, Some((&grants, plugins))).unwrap();
        let names: Vec<_> = p.tools().into_iter().map(|t| t.name).collect();
        assert_eq!(names, ["ls", "find", "grep", "read_lines", "read", "peek"]);
        assert!(!p.instructions().contains("PRIVATE"));
        assert_eq!(
            call(&p, "peek", json!({"path":"info.rs"}), ""),
            "E_ZERO reference"
        );
        let Request::Observed(err) = p.inspect(&ToolCall {
            id: "alias".into(),
            name: "peek".into(),
            arguments: json!({"path":"src/a.rs"}),
        }) else {
            panic!()
        };
        assert!(err.failed && !err.content.contains("PRIVATE"));
    }
    assert_eq!(q.remaining(), 4 * FILE + 1);
    let bad = [grant("src/a.rs")];
    assert!(matches!(
        q.select(&windows, Some((&bad, registry(&[])))),
        Err(Error::Denied)
    ));
}
#[test]
fn all_collisions_and_128_boundary() {
    let repo = Repo::new();
    let mut q = repo.open(2 * SCAN);
    let report = accepted(&mut q);
    let windows = [authorize(&q, &report.files()[0])];
    let mut grants = [grant("info.rs")];
    for name in ["ls", "find", "grep", "read_lines"] {
        assert!(matches!(
            q.select(&windows, Some((&grants, registry(&[name.into()])))),
            Err(Error::Denied)
        ));
    }
    let names: Vec<_> = (0..124).map(|i| format!("tool{i}")).collect();
    assert_eq!(
        q.select(&windows, Some((&grants, registry(&names[..123]))))
            .unwrap()
            .tools()
            .len(),
        128
    );
    assert!(matches!(
        q.select(&windows, Some((&grants, registry(&names)))),
        Err(Error::Limit)
    ));
    grants[0].writable = true;
    assert!(matches!(
        q.select(&windows, Some((&grants, registry(&[])))),
        Err(Error::Denied)
    ));
}
#[test]
fn revoke_root_and_cancel_block_all_routes() {
    for cancel in [true, false] {
        let repo = Repo::new();
        let mut q = repo.open(3 * SCAN);
        let report = accepted(&mut q);
        let windows = [authorize(&q, &report.files()[0])];
        let code = if cancel { "cancelled" } else { "denied" };
        {
            let p = q.select(&windows, None).unwrap();
            if cancel {
                repo.stop.cancel()
            } else {
                repo.roots.revoke()
            }
            grep(&p, code);
            call(&p, "read_lines", args(&p), code);
        }
        assert!(q.preview(&report.files()[0], 2..=2).is_err());
        assert!(q.locate().is_err());
    }
}

#[test]
fn pages_cost_no_extra_scan_and_do_not_cross_a_new_publication() {
    let repo = Repo::new();
    fs::write(repo.root.path().join("repo/src/a.rs"), "E_ZERO".repeat(25)).unwrap();
    let mut q = repo.open(SCAN);
    let old = {
        let p = q.locate().unwrap();
        let first = grep(&p, "");
        let second = call(
            &p,
            "grep",
            json!({"term":"E_ZERO","cursor":first["next"]}),
            "",
        );
        assert_eq!(second["id"], first["id"]);
        assert_eq!(second["rows"][0]["byte"], 72);
        second
    };
    assert_eq!(q.remaining(), 0);
    {
        let p = q.locate().unwrap();
        call(
            &p,
            "grep",
            json!({"term":"E_ZERO","cursor":old["next"]}),
            "cursor",
        );
        grep(&p, "read_limit");
    }
    assert!(matches!(
        q.accept(old["id"].as_str().unwrap()),
        Err(Error::Conflict)
    ));
}

#[test]
fn mixed_prompt_preserves_the_exact_tree() {
    let repo = Repo::new();
    let tree = "src-next";
    let dir = repo.root.path().join("repo");
    fs::rename(dir.join("src"), dir.join(tree)).unwrap();
    let mut q = repo
        .task
        .inquiry(tree, &["rs"], &repo.stop, 2 * SCAN)
        .unwrap();
    let search = q.locate().unwrap();
    let first = search.instructions();
    let page = grep(&search, "");
    drop(search);
    let report = q.accept(page["id"].as_str().unwrap()).unwrap();
    let windows = [authorize(&q, &report.files()[0])];
    let prompt = q.select(&windows, None).unwrap().instructions();
    let scope = first.lines().last().unwrap();
    assert_eq!(serde_json::from_str::<Value>(scope).unwrap()["tree"], tree);
    assert_eq!(prompt.lines().nth(1), Some(scope));
    assert!(first.contains("不声称读取原文"));
    assert!(!prompt.contains("不声称读取原文"));
    assert!(prompt.contains("新命中不增加原文许可"));
}

#[path = "coding_inquiry/managed.rs"]
mod managed;

#[tokio::test(flavor = "current_thread")]
async fn no_side_effects_even_for_a_direct_perform_call() {
    let repo = Repo::new();
    let mut q = repo.open(2 * SCAN);
    let report = accepted(&mut q);
    let windows = [authorize(&q, &report.files()[0])];
    let attempt = ToolCall {
        id: "direct".into(),
        name: "write".into(),
        arguments: json!({"path":"src/a.rs","text":"modified"}),
    };
    let mut product = q.select(&windows, None).unwrap();
    assert!(matches!(
        product.perform(&attempt, "v1", &repo.stop).await,
        Err(loushang::agent::Failure::Policy)
    ));
    assert_eq!(
        fs::read_to_string(repo.root.path().join("repo/src/a.rs")).unwrap(),
        "PRIVATE\nE_ZERO\n"
    );
}

#[test]
fn rejected_rebuild_discards_pending_report_but_retains_the_charge() {
    let repo = Repo::new();
    let mut q = repo.open(2 * SCAN + 3 * FILE + 1);
    let report = accepted(&mut q);
    let windows = [authorize(&q, &report.files()[0])];
    let pending = grep(&q.locate().unwrap(), "");
    assert!(matches!(
        q.select(
            &windows,
            Some((&[grant("info.rs")], registry(&["grep".into()])))
        ),
        Err(Error::Denied)
    ));
    assert_eq!(q.remaining(), 0);
    assert!(matches!(
        q.accept(pending["id"].as_str().unwrap()),
        Err(Error::Conflict)
    ));
}
