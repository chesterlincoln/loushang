use super::*;
use crate::hosting::WorkspaceRoots;
use crate::production::coding::study::Window;
use std::{fs, os::unix::fs::PermissionsExt};

fn observe(product: &dyn Product, name: &str, arguments: Value) -> Value {
    let Request::Observed(outcome) = product.inspect(&ToolCall {
        id: "hit".into(),
        name: name.into(),
        arguments,
    }) else {
        panic!()
    };
    assert!(!outcome.failed, "{}", outcome.content);
    serde_json::from_str(&outcome.content).unwrap()
}

#[test]
fn approved_location_reaches_study_only_on_original_scope() {
    let root = tempfile::tempdir().unwrap();
    let private = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    fs::write(root.path().join("bill.rs"), "PRIVATE\nE_ZERO").unwrap();
    let roots = WorkspaceRoots::open(root.path(), private.path(), &[]).unwrap();
    let task = Project::open(&roots, "查找 E_ZERO").unwrap();
    let stop = Cancellation::new();
    let mut search = task.search(".", &["rs"], &stop).unwrap();
    let page = observe(&search, "grep", json!({"term":"E_ZERO","cursor":""}));
    let report = search.take_report(page["id"].as_str().unwrap()).unwrap();
    let file = &report.files()[0];
    let n = file.locations()[0].line;
    let part = search.discovery().read_lines(file, n..=n, &stop).unwrap();
    assert_eq!(part.text(), "E_ZERO");
    let selection = [Window {
        file,
        lines: n..=n,
        digest: part.digest(),
    }];
    let other = Scope::open(&task, ".", &["rs"]).unwrap();
    assert!(matches!(
        other.select(&selection, &stop),
        Err(Error::Denied)
    ));
    let study = search.scope.select(&selection, &stop).unwrap();
    let menu: Value = serde_json::from_str(study.instructions().lines().last().unwrap()).unwrap();
    let lines = observe(
        &study,
        "read_lines",
        json!({"path":file.path(),"start":n,"end":n,"version":menu[0]["version"]}),
    );
    assert_eq!(lines["text"], "E_ZERO");
    assert_eq!(lines["range"], json!([2, 2]));
}
