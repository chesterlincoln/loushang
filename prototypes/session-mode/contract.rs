use loushang::harness::{
    Binding, Session, SessionDirectory,
    inputs::{self, Change, Lane, Request},
};
use std::{
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
    process::Command,
};

fn binding() -> Binding {
    Binding {
        session: "books".into(),
        product: "desk".into(),
        workspace: "one".into(),
        model: "offline".into(),
    }
}

fn request() -> Request {
    Request {
        id: "unit".into(),
        operator: "host".into(),
        change: Change::Submit {
            lane: Lane::Steering,
            text: "带单位".into(),
            configuration: "one".into(),
        },
    }
}

fn step(root: &Path, action: &str) {
    let dir = SessionDirectory::scan(root).unwrap();
    match action {
        "new" => drop(dir.create(binding()).unwrap()),
        "rename" => {
            Session::open(root, binding())
                .unwrap()
                .rename("op", 0, "复核")
                .unwrap();
        }
        "confirm" => {
            let item = dir.summary("books").unwrap();
            let snap = dir.preview(&item).unwrap();
            assert_eq!(
                snap.rename_sequence(&binding(), "op", 0, "复核").unwrap(),
                Some(1)
            );
            assert_eq!(snap.title(), Some("复核"));
        }
        "retire" => {
            let item = dir.summary("books").unwrap();
            assert_eq!(dir.retire(&item, "end", None).unwrap().revision, 1);
        }
        "receipt" => {
            let receipt = dir.retirement("books").unwrap().unwrap();
            assert_eq!(receipt.operation, "end");
            assert_eq!(receipt.revision, 1);
        }
        "queue" => {
            let mut q = inputs::create_first_with_inputs(
                &dir,
                &binding(),
                "start",
                "盘点",
                |_| true,
                |_| Ok(()),
            )
            .unwrap();
            assert!(q.change(request()).unwrap().fresh);
        }
        "read" => {
            let mut s = Session::open(root, binding()).unwrap();
            let view = s.inputs().unwrap();
            assert_eq!(view.records().len(), 1);
            assert!(view.records()[0].request == request());
        }
        _ => panic!(),
    }
}

fn run(root: &Path, mask: &str, action: &str) {
    let status = Command::new("/bin/sh")
        .env_clear()
        .args([
            "-ec",
            r#"umask "$1"; exec "$2" --exact permissions --nocapture"#,
            "case",
            mask,
        ])
        .arg(std::env::current_exe().unwrap())
        .current_dir(root)
        .env("LOUSHANG_PRIVATE_TEST", action)
        .status()
        .unwrap();
    for file in fs::read_dir(root).unwrap() {
        let file = file.unwrap();
        let m = file.metadata().unwrap();
        eprintln!(
            "{mask} {action} {:?} {:04o}",
            file.file_name(),
            m.mode() & 0o7777
        );
        assert!(m.is_file() && m.nlink() == 1);
        assert_eq!(m.mode() & 0o7777, 0o600);
    }
    assert!(status.success());
}

#[test]
fn permissions() {
    if let Ok(action) = std::env::var("LOUSHANG_PRIVATE_TEST") {
        let root = std::env::current_dir().unwrap();
        assert!(
            root.file_name()
                .unwrap()
                .as_encoded_bytes()
                .starts_with(b"session-mode-")
        );
        step(&root, &action);
        return;
    }
    let fresh = || {
        tempfile::Builder::new()
            .prefix("session-mode-")
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir()
            .unwrap()
    };
    for mask in ["0477", "0277"] {
        let plain = fresh();
        let root = plain.path();
        run(root, mask, "new");
        run(root, mask, "rename");
        run(root, "0077", "confirm");
        run(root, mask, "retire");
        run(root, "0077", "receipt");
        let queued = fresh();
        run(queued.path(), mask, "queue");
        run(queued.path(), "0077", "read");
    }
}
