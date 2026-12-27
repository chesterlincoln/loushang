#[path = "coding_search/managed.rs"]
mod managed;

use loushang::{
    ai::ToolCall,
    harness::governance::{Product, Request},
    hosting::{Cancellation, Error, WorkspaceRoots},
    production::coding::project::{Project, Search},
};
use serde_json::{Value, json};
use std::{fs, os::unix::fs::DirBuilderExt};
use tempfile::TempDir;

struct Repo {
    tmp: TempDir,
    roots: WorkspaceRoots,
    project: Project,
    stop: Cancellation,
}
impl Repo {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        let state = tmp.path().join("state");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::DirBuilder::new().mode(0o700).create(&state).unwrap();
        let roots = WorkspaceRoots::open(root, state, &[]).unwrap();
        let project = Project::open(&roots, "查找错误").unwrap();
        Self {
            tmp,
            roots,
            project,
            stop: Cancellation::new(),
        }
    }
    fn write(&self, path: &str, data: impl AsRef<[u8]>) {
        let file = self.tmp.path().join("repo").join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, data).unwrap();
    }
    fn open(&self) -> Search<'_> {
        self.project.search("src", &["rs"], &self.stop).unwrap()
    }
}
fn inspect(search: &Search<'_>, name: &str, args: Value, code: &str) -> Value {
    let Request::Observed(result) = search.inspect(&ToolCall {
        id: "a".into(),
        name: name.into(),
        arguments: args,
    }) else {
        panic!("unexpected effect")
    };
    assert_eq!(result.failed, !code.is_empty(), "{}", result.content);
    assert!(result.content.len() < 8192 && !result.content.contains("PRIVATE"));
    let data: Value = serde_json::from_str(&result.content).unwrap();
    if result.failed {
        assert_eq!(data["code"], code);
        assert!(data["hint"].is_string() && data.get("rows").is_none());
    }
    data
}
fn call(search: &Search<'_>, name: &str, term: &str, cursor: &str, code: &str) -> Value {
    inspect(search, name, json!({"term":term,"cursor":cursor}), code)
}
fn first(search: &Search<'_>, name: &str, term: &str) -> Value {
    call(search, name, term, "", "")
}

#[test]
fn scope_and_positions_are_exact() {
    let repo = Repo::new();
    repo.write("src/lib.rs", "PRIVATE\n红bug bug\nBug");
    repo.write("src/log/a.rs", "debug");
    repo.write("src/log/b.rs", "...");
    repo.write("src2/PRIVATE.rs", "bug");
    let search = repo.open();
    assert_eq!(
        first(&search, "ls", "src")["rows"],
        json!([{"path":"src/lib.rs","kind":"file"},{"path":"src/log","kind":"directory"}])
    );
    assert_eq!(
        first(&search, "ls", "src/log")["rows"],
        json!([{"path":"src/log/a.rs","kind":"file"},{"path":"src/log/b.rs","kind":"file"}])
    );
    assert_eq!(
        first(&search, "find", "g/a")["rows"],
        json!([{"path":"src/log/a.rs"}])
    );
    let result = first(&search, "grep", "bug");
    assert_eq!(
        result["rows"],
        json!([{"path":"src/lib.rs","line":2,"byte":11},{"path":"src/lib.rs","line":2,"byte":15},{"path":"src/log/a.rs","line":1,"byte":2}])
    );
    for key in ["incomplete", "truncated"] {
        assert_eq!(result[key], false);
    }
    assert_eq!(result["next"], "");
    let empty = first(&search, "grep", "b.g");
    assert_eq!(empty["rows"], json!([]));
    assert_eq!(empty["incomplete"], false);
}
#[test]
fn omissions_distinct_from_empty_and_denial() {
    let repo = Repo::new();
    repo.write("src/PRIVATE.txt", "bug");
    repo.write("src/.PRIVATE.rs", "bug");
    repo.write("src/target/PRIVATE.rs", "bug");
    repo.write("src/data.rs", [0, 1]);
    repo.write("src/large.rs", vec![1; 262145]);
    let search = repo.open();
    let page = first(&search, "grep", "bug");
    assert_eq!(page["rows"], json!([]));
    assert_eq!(
        page["omissions"],
        json!(["excluded", "non_text", "too_large"])
    );
    assert_eq!(page["incomplete"], true);
    assert_eq!(
        first(&search, "find", "data")["omissions"],
        json!(["excluded", "too_large"])
    );
    for x in [".", "src2", "src/../src", "/src", "src//log", "src/\n"] {
        call(&search, "ls", x, "", "denied");
    }
}
#[test]
fn invalid_arguments_do_not_change_scope() {
    let repo = Repo::new();
    let search = repo.open();
    for term in ["", "\0", "\n", "\r", &"x".repeat(257)] {
        call(&search, "grep", term, "", "term");
    }
    first(&search, "find", &"x".repeat(256));
    call(&search, "read", "name", "", "name");
    inspect(
        &search,
        "grep",
        json!({"term":"a","cursor":"","tree":"."}),
        "arguments",
    );
    inspect(&search, "ls", json!({"term":1,"cursor":""}), "arguments");
    assert!(matches!(
        repo.project.search("../", &["rs"], &repo.stop),
        Err(Error::Denied)
    ));
}
#[test]
fn pages_are_single_use_and_do_not_rescan() {
    let repo = Repo::new();
    repo.write("src/log.rs", "x".repeat(13));
    let search = repo.open();
    let a = first(&search, "grep", "x");
    assert_eq!(a["rows"].as_array().unwrap().len(), 12);
    assert_eq!(a["truncated"], true);
    let next = a["next"].as_str().unwrap();
    assert!(!next.is_empty());
    repo.write("src/log.rs", "gone");
    call(&search, "find", "x", next, "cursor");
    call(&search, "grep", "y", next, "cursor");
    call(&repo.open(), "grep", "x", next, "cursor");
    let b = call(&search, "grep", "x", next, "");
    assert_eq!(a["id"], b["id"]);
    assert_eq!(b["rows"], json!([{"path":"src/log.rs","line":1,"byte":12}]));
    assert_eq!(b["next"], "");
    assert_eq!(b["truncated"], false);
    call(&search, "grep", "x", next, "cursor");
    let c = first(&search, "grep", "x");
    assert_eq!(c["rows"], json!([]));
    assert_ne!(c["id"], a["id"]);
}
#[test]
fn limits_invalidate_old_report() {
    let repo = Repo::new();
    repo.write("src/a.rs", "x".repeat(4096));
    let mut search = repo.open();
    let first_page = first(&search, "grep", "x");
    repo.write("src/a.rs", "x".repeat(4097));
    call(&search, "grep", "x", "", "scan_limit");
    call(
        &search,
        "grep",
        "x",
        first_page["next"].as_str().unwrap(),
        "cursor",
    );
    assert!(matches!(
        search.take_report(first_page["id"].as_str().unwrap()),
        Err(Error::Conflict)
    ));
    assert_eq!(first(&search, "grep", "xxx")["truncated"], true);
}
#[test]
fn handoff_rechecks_original_candidate() {
    let repo = Repo::new();
    repo.write("src/a.rs", "head\nerror");
    let mut search = repo.open();
    let page = first(&search, "grep", "error");
    let id = page["id"].as_str().unwrap();
    assert!(matches!(search.take_report("wrong"), Err(Error::Conflict)));
    let report = search.take_report(id).unwrap();
    assert!(matches!(search.take_report(id), Err(Error::Conflict)));
    let file = &report.files()[0];
    let lines = |s: &Search<'_>| s.discovery().read_lines(file, 2..=2, &repo.stop);
    assert_eq!(lines(&search).unwrap().text(), "error");
    assert!(matches!(lines(&repo.open()), Err(Error::Denied)));
    repo.write("src/a.rs", "tail\nerror");
    assert!(matches!(lines(&search), Err(Error::Conflict)));
}
#[test]
fn cancel_blocks_remaining_reads() {
    let repo = Repo::new();
    repo.write("src/probe.rs", "x".repeat(13));
    let mut search = repo.open();
    let page = first(&search, "grep", "x");
    repo.stop.cancel();
    repo.write("src/after.rs", "x");
    call(
        &search,
        "grep",
        "x",
        page["next"].as_str().unwrap(),
        "cancelled",
    );
    call(&search, "grep", "x", "", "cancelled");
    assert!(matches!(
        search.take_report(page["id"].as_str().unwrap()),
        Err(Error::Cancelled)
    ));
    assert!(matches!(
        repo.project.search("src", &["rs"], &repo.stop),
        Err(Error::Cancelled)
    ));
}
#[test]
fn revocation_blocks_pages_and_take() {
    let repo = Repo::new();
    repo.write("src/a.rs", "x".repeat(13));
    let mut search = repo.open();
    let page = first(&search, "grep", "x");
    repo.roots.revoke();
    for cursor in [page["next"].as_str().unwrap(), ""] {
        call(&search, "grep", "x", cursor, "denied");
    }
    call(&search, "ls", "src", "", "denied");
    assert!(matches!(
        search.take_report(page["id"].as_str().unwrap()),
        Err(Error::Denied)
    ));
}
#[test]
fn subtree_replaced_between_scans() {
    let repo = Repo::new();
    let search = repo.open();
    first(&search, "ls", "src");
    let tree = repo.tmp.path().join("repo/src");
    fs::rename(&tree, tree.with_file_name("old")).unwrap();
    repo.write("src/PRIVATE.rs", "bug");
    call(&search, "grep", "bug", "", "changed");
}

#[tokio::test(flavor = "current_thread")]
async fn never_perform_effects() {
    let repo = Repo::new();
    let mut search = repo.open();
    let call = ToolCall {
        id: "x".into(),
        name: "write".into(),
        arguments: json!({"path":"src/new.rs"}),
    };
    assert!(matches!(
        search.perform(&call, "v", &repo.stop).await,
        Err(loushang::agent::Failure::Policy)
    ));
    assert!(!repo.tmp.path().join("repo/src/new.rs").exists());
}

#[test]
fn longest_path_full_page_and_oversized_inputs() {
    let repo = Repo::new();
    let dir = format!("src/{}", vec!["d".repeat(128); 3].join("/"));
    let path = format!("{dir}/{}.rs", "z".repeat(118));
    assert_eq!(path.len(), 512);
    let data = "\n".repeat(262144 - 13) + "xxxxxxxxxxxxx";
    repo.write(&path, data);
    repo.write("src/oversize.rs", vec![1; 262145]);
    repo.write("src/binary.rs", [0]);
    repo.write("src/PRIVATE.txt", "x");
    let search = repo.open();
    let page = first(&search, "grep", "x");
    let rows = page["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 12);
    for (index, row) in rows.iter().enumerate() {
        assert_eq!(*row, json!({"path":path,"byte":262131+index,"line":262132}));
    }
    assert_eq!(
        page["omissions"],
        json!(["excluded", "non_text", "too_large"])
    );
    assert_eq!(page["truncated"], true);
    assert_eq!(page["incomplete"], true);
    println!("full page {} bytes", page.to_string().len());
    for name in ["find", "grep"] {
        call(&search, name, &"红".repeat(86), "", "term");
    }
    call(&search, "ls", &format!("{path}x"), "", "denied");
    call(&search, "grep", "x", &"x".repeat(8193), "cursor");
    let tail = call(&search, "grep", "x", page["next"].as_str().unwrap(), "");
    assert_eq!(
        tail["rows"],
        json!([{"path":path,"byte":262143,"line":262132}])
    );
}
#[test]
fn traversal_overflow_is_not_an_empty_directory() {
    let repo = Repo::new();
    repo.write(&format!("src/{}a.rs", "a/".repeat(33)), "ok");
    let search = repo.open();
    for (name, term) in [("ls", "src"), ("find", "missing"), ("grep", "missing")] {
        call(&search, name, term, "", "scan_limit");
    }
}

#[test]
fn exact_page_ends_without_a_phantom_cursor() {
    let repo = Repo::new();
    let search = repo.open();
    for i in 0..12 {
        repo.write(&format!("src/{i:02}.rs"), "x");
    }
    let queries = [("ls", "src"), ("find", ".rs"), ("grep", "x")];
    for (name, term) in queries {
        let page = first(&search, name, term);
        assert_eq!(page["truncated"], false);
        assert_eq!(page["next"], "");
        assert_eq!(page["rows"].as_array().unwrap().len(), 12);
    }
    repo.write("src/12.rs", "x");
    for (name, term) in queries {
        let page = first(&search, name, term);
        assert_eq!(page["truncated"], true);
        let end = call(&search, name, term, page["next"].as_str().unwrap(), "");
        assert_eq!(end["rows"].as_array().unwrap().len(), 1);
        assert_eq!(end["rows"][0]["path"], "src/12.rs");
        assert_eq!(end["next"], "");
    }
}
