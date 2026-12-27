use loushang::{
    ai::ToolCall,
    harness::{
        governance::{Product, Request},
        plugins::Registry,
    },
    hosting::{
        Cancellation, Error, Grant, WorkspaceRoots,
        discovery::{Found, Query},
    },
    production::coding::{
        project::{Profile, Project},
        study::{Scope, Window},
    },
};
use serde_json::{Value, json};
use std::{fs, ops::RangeInclusive, os::unix::fs::DirBuilderExt};

struct Local(tempfile::TempDir, WorkspaceRoots);
impl Local {
    fn new(body: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        let state = dir.path().join("state");
        fs::create_dir(&repo).unwrap();
        fs::DirBuilder::new().mode(0o700).create(&state).unwrap();
        fs::write(repo.join("a.rs"), body).unwrap();
        let roots = WorkspaceRoots::open(repo, state, &[]).unwrap();
        Self(dir, roots)
    }
    fn task(&self) -> Project {
        Project::open(&self.1, "解释").unwrap()
    }
    fn file(&self, name: &str) -> std::path::PathBuf {
        self.0.path().join("repo").join(name)
    }
}

fn permit<'a>(scope: &Scope<'_>, file: &'a Found, lines: RangeInclusive<usize>) -> Window<'a> {
    let digest = scope
        .discovery()
        .read_lines(file, lines.clone(), &Cancellation::new())
        .unwrap()
        .digest();
    Window {
        file,
        lines,
        digest,
    }
}
fn menu(product: &dyn Product) -> Value {
    serde_json::from_str(product.instructions().lines().last().unwrap()).unwrap()
}
fn ask(product: &dyn Product, index: usize, start: usize, end: usize) -> Value {
    let row = &menu(product)[index];
    json!({"path":row["path"],"version":row["version"],"start":start,"end":end})
}
fn read(product: &dyn Product, args: Value, fail: bool) -> Value {
    let call = ToolCall {
        name: "read_lines".into(),
        id: "read".into(),
        arguments: args,
    };
    let Request::Observed(out) = product.inspect(&call) else {
        panic!("unexpected proposal")
    };
    assert_eq!(out.failed, fail);
    assert!(out.content.len() <= 8192);
    serde_json::from_str(&out.content).unwrap()
}

#[test]
fn nearby_lines_keep_their_version_and_endings() {
    let host = Local::new("private\n参数\r\namount()\n\n后文");
    let task = host.task();
    let scope = Scope::open(&task, ".", &["rs"]).unwrap();
    let stop = Cancellation::new();
    let report = scope
        .discovery()
        .inspect(Query::Literal("amount"), &stop)
        .unwrap();
    let file = &report.files()[0];
    let study = scope.select(&[permit(&scope, file, 2..=5)], &stop).unwrap();
    let n = file.locations()[0].line;
    let one = read(&study, ask(&study, 0, n, n), false);
    assert_eq!(one["text"], "amount()\n");
    let full = read(&study, ask(&study, 0, 2, 5), false);
    assert_eq!(
        full,
        json!({"path":"a.rs","source":"worktree","version":one["version"],"allowed":[2,5],"range":[2,5],"text":"参数\r\namount()\n\n后文"})
    );
    assert!(!study.instructions().contains("private"));
    assert_eq!(study.tools().len(), 1);
}

#[test]
fn all_three_queries_detect_changes_outside_the_window() {
    for changed in ["hit\nchanged\n", "hit\nnew\n"] {
        for query in [Query::List, Query::Path("a.rs"), Query::Literal("hit")] {
            let host = Local::new("hit\nold\n");
            let task = host.task();
            let scope = Scope::open(&task, ".", &["rs"]).unwrap();
            let stop = Cancellation::new();
            let report = scope.discovery().inspect(query, &stop).unwrap();
            let f = &report.files()[0];
            let mut wrong = permit(&scope, f, 1..=1);
            wrong.digest[0] ^= 1;
            assert!(matches!(
                scope.select(&[wrong], &stop),
                Err(Error::Conflict)
            ));
            let study = scope.select(&[permit(&scope, f, 1..=1)], &stop).unwrap();
            let args = ask(&study, 0, 1, 1);
            assert_eq!(read(&study, args.clone(), false)["text"], "hit\n");
            fs::write(host.file("a.rs"), changed).unwrap();
            assert_eq!(read(&study, args, true)["code"], "stale");
        }
    }
}

#[test]
fn replacement_cannot_be_continued_and_reopening_needs_a_new_version() {
    let host = Local::new("same");
    let task = host.task();
    let scope = Scope::open(&task, ".", &["rs"]).unwrap();
    let stop = Cancellation::new();
    let report = scope.discovery().inspect(Query::List, &stop).unwrap();
    let entry = permit(&scope, &report.files()[0], 1..=1);
    let other = Scope::open(&task, ".", &["rs"]).unwrap();
    assert!(matches!(
        other.select(std::slice::from_ref(&entry), &stop),
        Err(Error::Denied)
    ));
    let study = scope.select(&[entry], &stop).unwrap();
    let original = ask(&study, 0, 1, 1);
    fs::write(host.file("tmp"), "same").unwrap();
    fs::rename(host.file("tmp"), host.file("a.rs")).unwrap();
    assert_eq!(read(&study, original.clone(), true)["code"], "stale");
    let fresh = other.discovery().inspect(Query::List, &stop).unwrap();
    let next = other
        .select(&[permit(&other, &fresh.files()[0], 1..=1)], &stop)
        .unwrap();
    assert_ne!(study.revision(), next.revision());
    assert_eq!(read(&next, original, true)["code"], "version");
    assert_eq!(read(&next, ask(&next, 0, 1, 1), false)["text"], "same");
}

#[test]
fn path_errors_are_correctable_without_disclosing_files() {
    let host = Local::new("secret\namount()\nprivate");
    fs::write(host.file("private.rs"), "other").unwrap();
    let task = host.task();
    let scope = Scope::open(&task, ".", &["rs"]).unwrap();
    let stop = Cancellation::new();
    let report = scope.discovery().inspect(Query::List, &stop).unwrap();
    let study = scope
        .select(&[permit(&scope, &report.files()[0], 2..=2)], &stop)
        .unwrap();
    assert!(!study.instructions().contains("private.rs"));
    for path in ["private.rs", "missing.rs", "../a.rs", "./a.rs"] {
        let mut args = ask(&study, 0, 2, 2);
        args["path"] = json!(path);
        let err = read(&study, args, true);
        assert_eq!(
            err,
            json!({"code":"path","field":"path","hint":"从行段清单复制相对路径和对应版本"})
        );
    }
    for (start, end) in [(0, 2), (1, 2), (2, 3), (3, 2)] {
        assert_eq!(
            read(&study, ask(&study, 0, start, end), true)["code"],
            "range"
        );
    }
    let mut extra = ask(&study, 0, 2, 2);
    extra["ignore"] = json!(true);
    assert_eq!(read(&study, extra, true)["code"], "arguments");
    assert_eq!(
        read(&study, ask(&study, 0, 2, 2), false)["text"],
        "amount()\n"
    );
}

#[test]
fn scopes_are_bounded_and_versions_do_not_cross_paths() {
    let host = Local::new("");
    for i in 1..9 {
        fs::write(host.file(&format!("f{i}.rs")), "same").unwrap()
    }
    let task = host.task();
    let scope = Scope::open(&task, ".", &["rs"]).unwrap();
    let stop = Cancellation::new();
    let report = scope.discovery().inspect(Query::List, &stop).unwrap();
    let windows: Vec<_> = report
        .files()
        .iter()
        .map(|f| permit(&scope, f, 1..=1))
        .collect();
    assert!(matches!(scope.select(&windows, &stop), Err(Error::Limit)));
    let study = scope.select(&windows[..8], &stop).unwrap();
    let empty = read(&study, ask(&study, 0, 1, 1), false);
    assert_eq!(empty["text"], "");
    assert_eq!(empty["range"], Value::Null);
    let mut args = ask(&study, 1, 1, 1);
    args["path"] = json!("f2.rs");
    assert_eq!(read(&study, args, true)["code"], "version");
}

#[test]
fn limits_apply_to_the_requested_span_and_to_encoded_json() {
    let host = Local::new(&format!(
        "{}{}\nend",
        "x\n".repeat(65),
        "\u{1}".repeat(1400)
    ));
    let task = host.task();
    let scope = Scope::open(&task, ".", &["rs"]).unwrap();
    let stop = Cancellation::new();
    let report = scope.discovery().inspect(Query::List, &stop).unwrap();
    let f = &report.files()[0];
    let study = scope.select(&[permit(&scope, f, 1..=67)], &stop).unwrap();
    assert_eq!(
        read(&study, ask(&study, 0, 1, 64), false)["text"],
        "x\n".repeat(64)
    );
    assert_eq!(read(&study, ask(&study, 0, 1, 65), true)["code"], "range");
    assert_eq!(read(&study, ask(&study, 0, 4, 3), true)["code"], "range");
    assert_eq!(read(&study, ask(&study, 0, 66, 66), true)["code"], "budget");
    assert_eq!(read(&study, ask(&study, 0, 67, 67), false)["text"], "end");
}

#[test]
fn cancelled_or_revoked_access_never_returns_more_text() {
    let host = Local::new("before");
    let task = host.task();
    let scope = Scope::open(&task, ".", &["rs"]).unwrap();
    let stop = Cancellation::new();
    let report = scope.discovery().inspect(Query::List, &stop).unwrap();
    let windows = [permit(&scope, &report.files()[0], 1..=1)];
    let study = scope.select(&windows, &stop).unwrap();
    stop.cancel();
    assert_eq!(
        read(&study, ask(&study, 0, 1, 1), true)["code"],
        "cancelled"
    );
    assert!(matches!(
        scope.select(&windows, &stop),
        Err(Error::Cancelled)
    ));
    let live = scope.select(&windows, &Cancellation::new()).unwrap();
    host.1.revoke();
    assert_eq!(read(&live, ask(&live, 0, 1, 1), true)["code"], "stale");
}

fn alias(name: &str) -> Registry {
    let mut plugins = Registry::new(&["read"]).unwrap();
    let rev=plugins.install(&json!({"version":1,"id":"local","capabilities":[{"name":name,"operation":"read","description":"custom"}]}).to_string()).unwrap();
    plugins.enable(&rev, &["read"]).unwrap();
    plugins
}

#[tokio::test(flavor = "current_thread")]
async fn whole_file_tools_cannot_bypass_a_window() {
    let host = Local::new("private\namount()");
    fs::write(host.file("b.rs"), "visible").unwrap();
    let task = host.task();
    let scope = Scope::open(&task, ".", &["rs"]).unwrap();
    let stop = Cancellation::new();
    let report = scope.discovery().inspect(Query::List, &stop).unwrap();
    let windows = [permit(&scope, &report.files()[0], 2..=2)];
    let combine = |path: &str, name: &str| {
        let grant = Grant {
            path: path.into(),
            writable: true,
        };
        scope.select(&windows, &stop).unwrap().with_files(
            Profile::Development,
            std::slice::from_ref(&grant),
            vec![grant.clone()],
            alias(name),
        )
    };
    assert!(matches!(combine("a.rs", "peek"), Err(Error::Denied)));
    assert!(matches!(combine("b.rs", "read_lines"), Err(Error::Denied)));
    let mut product = combine("b.rs", "peek").unwrap();
    let names: Vec<_> = product.tools().into_iter().map(|t| t.name).collect();
    assert_eq!(names, ["read_lines", "read", "write", "peek"]);
    for name in ["read", "peek"] {
        let call = ToolCall {
            name: name.into(),
            id: "x".into(),
            arguments: json!({"path":"a.rs"}),
        };
        assert!(
            matches!(product.inspect(&call),Request::Observed(out) if out.failed && !out.content.contains("private"))
        );
    }
    let change = ToolCall {
        name: "write".into(),
        id: "y".into(),
        arguments: json!({"path":"b.rs","text":"new"}),
    };
    let Request::Approval { version, .. } = product.inspect(&change) else {
        panic!("missing review")
    };
    assert_eq!(
        product.impact(&change, &version).unwrap().unwrap().target,
        "b.rs"
    );
    // 仅作执行端拒绝反例，旧提案版本不可用于另一装配，取消后不得执行。
    let mut other = combine("b.rs", "peek").unwrap();
    assert!(
        other
            .perform(&change, &version, &stop)
            .await
            .unwrap()
            .failed
    );
    stop.cancel();
    assert!(matches!(
        product.perform(&change, &version, &stop).await,
        Err(loushang::agent::Failure::Cancelled)
    ));
    assert_eq!(fs::read_to_string(host.file("b.rs")).unwrap(), "visible");
}

#[test]
fn selection_and_attachment_are_fail_closed() {
    let host = Local::new("first");
    let task = host.task();
    let scope = Scope::open(&task, ".", &["rs"]).unwrap();
    let stop = Cancellation::new();
    let report = scope.discovery().inspect(Query::List, &stop).unwrap();
    let file = &report.files()[0];
    let one = || permit(&scope, file, 1..=1);
    assert!(matches!(scope.select(&[], &stop), Err(Error::Denied)));
    assert!(matches!(
        scope.select(&[one(), one()], &stop),
        Err(Error::Denied)
    ));
    assert!(matches!(
        scope.select(&[permit(&scope, file, 1..=2)], &stop),
        Err(Error::Denied)
    ));
    let study = scope.select(&[one()], &stop).unwrap();
    stop.cancel();
    let g = Grant {
        path: "missing.rs".into(),
        writable: false,
    };
    assert!(matches!(
        study.with_files(
            Profile::ReadOnly,
            std::slice::from_ref(&g),
            vec![g.clone()],
            alias("other")
        ),
        Err(Error::Cancelled)
    ));
}

#[test]
fn exact_wire_budget_includes_metadata() {
    let sample = |len: usize, fail: bool| {
        let host = Local::new(&"x".repeat(len));
        let task = host.task();
        let scope = Scope::open(&task, ".", &["rs"]).unwrap();
        let stop = Cancellation::new();
        let report = scope.discovery().inspect(Query::List, &stop).unwrap();
        let study = scope
            .select(&[permit(&scope, &report.files()[0], 1..=1)], &stop)
            .unwrap();
        read(&study, ask(&study, 0, 1, 1), fail)
    };
    let fitting = 8192 - (sample(1, false).to_string().len() - 1);
    assert_eq!(sample(fitting, false).to_string().len(), 8192);
    assert_eq!(sample(fitting + 1, true)["code"], "budget");
}

#[test]
fn moving_the_hit_requires_searching_and_authorizing_again() {
    let host = Local::new("old\nhit\nend\n");
    let task = host.task();
    let scope = Scope::open(&task, ".", &["rs"]).unwrap();
    let stop = Cancellation::new();
    let find = || {
        scope
            .discovery()
            .inspect(Query::Literal("hit"), &stop)
            .unwrap()
    };
    let first = find();
    let original = &first.files()[0];
    let n = original.locations()[0].line;
    let old = scope
        .select(&[permit(&scope, original, n..=n)], &stop)
        .unwrap();
    let args = ask(&old, 0, n, n);
    assert_eq!(read(&old, args.clone(), false)["text"], "hit\n");
    fs::write(host.file("a.rs"), "new\nend\nhit\n").unwrap();
    assert_eq!(read(&old, args.clone(), true)["code"], "stale");
    let latest = find();
    let found = &latest.files()[0];
    let line = found.locations()[0].line;
    assert_eq!((n, line), (2, 3));
    let renewed = scope
        .select(&[permit(&scope, found, line..=line)], &stop)
        .unwrap();
    assert_eq!(read(&renewed, args, true)["code"], "version");
    let out = read(&renewed, ask(&renewed, 0, line, line), false);
    assert_eq!(out["range"], json!([3, 3]));
    assert_eq!(out["text"], "hit\n");
}

#[path = "coding_study/managed.rs"]
mod managed;
