//! Only the public binary, isolated state, and no provider credentials.
use std::{
    os::unix::fs::PermissionsExt,
    process::{Command, Output, Stdio},
};
const BIN: &str = env!("CARGO_BIN_EXE_loushang");
fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .env_clear()
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}
#[test]
fn select_before_io_and_show_missing_key() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("project");
    let root = root.to_str().unwrap();
    let state = d.path().join("state");
    let state = state.to_str().unwrap();
    assert!(run(&["sample", "--root", root]).status.success());
    assert!(!run(&["sample", "--root", root]).status.success());
    let models = run(&["models"]);
    let listing = String::from_utf8(models.stdout).unwrap();
    assert_eq!(listing.lines().count(), 44);
    assert!(listing.contains("deepseek:openai-completions:deepseek-v4-pro"));
    assert!(listing.contains("https://api.deepseek.com"));
    let launch = |program: &str| {
        run(&[
            "cli",
            "--root",
            root,
            "--state",
            state,
            "--read",
            "addition.py",
            "--model",
            "deepseek:deepseek-v4-pro",
            "--check",
            program,
        ])
    };
    for cmd in ["python3", "/bin/sh", "/usr/bin/../bin/true"] {
        assert_eq!(launch(cmd).status.code(), Some(2));
    }
    let ok = launch("/usr/bin/true");
    assert!(ok.status.success());
    assert!(
        String::from_utf8(ok.stdout)
            .unwrap()
            .contains("未配置 DEEPSEEK_API_KEY")
    );
    std::fs::set_permissions(state, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(launch("/usr/bin/true").status.code(), Some(2));
}
