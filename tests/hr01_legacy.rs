//! 仅作存储兼容夹具。构造旧版允许的同批重复记录，不经过新写入口。
use loushang::harness::{Action, Binding, Entry, Error, Session, State};
use sha2::{Digest, Sha256};
use std::{fs, os::unix::fs::PermissionsExt};
#[test]
fn legacy_pair_is_readable_but_never_reissued() {
    let dir = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let binding = Binding {
        session: "local".into(),
        product: "notes".into(),
        workspace: "local".into(),
        model: "offline".into(),
    };
    let key = |suffix: &str| format!("{}.{}", "a".repeat(64), suffix.repeat(64));
    let old = Action::Assistant {
        text: String::new(),
        calls: vec![key("1"), key("2")],
    };
    let entries = [
        Entry {
            sequence: 1,
            op: "one".into(),
            action: Action::Begin { prompt: "q".into() },
        },
        Entry {
            sequence: 2,
            op: "two".into(),
            action: old.clone(),
        },
    ];
    let digest = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(&binding, &entries)).unwrap())
    );
    let legacy =
        serde_json::json!({"format":1,"binding":binding,"entries":entries,"digest":digest});
    for (name, bytes) in [
        ("local.lock", vec![b'1']),
        ("local.json", serde_json::to_vec(&legacy).unwrap()),
    ] {
        let path = dir.path().join(name);
        fs::write(&path, bytes).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
    }
    let history = Session::inspect(dir.path(), &binding).unwrap().unwrap();
    assert_eq!(history.since(0).unwrap(), entries);
    assert_eq!(history.state(), &State::Running);
    let mut s = Session::open(dir.path(), binding).unwrap();
    assert_eq!(s.state(), &State::Idle);
    assert_eq!(s.since(2).unwrap()[0].action, Action::Interrupt);
    let ack = s.apply("two", old).unwrap();
    assert_eq!(ack.sequence, 2);
    assert!(!ack.fresh && !ack.permits_execution());
    s.apply(
        "new",
        Action::Begin {
            prompt: "new".into(),
        },
    )
    .unwrap();
    assert_eq!(
        s.apply(
            "next",
            Action::Assistant {
                text: "".into(),
                calls: vec![key("3")]
            }
        ),
        Err(Error::Conflict)
    );
    assert!(s.since(4).unwrap().is_empty());
}
