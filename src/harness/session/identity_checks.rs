use super::*;

fn binding() -> Binding {
    Binding {
        session: "notes".into(),
        product: "draft".into(),
        workspace: "local".into(),
        model: "offline".into(),
    }
}
fn begin() -> Action {
    Begin {
        prompt: "test".into(),
    }
}
fn batch(values: &[u8]) -> Action {
    let calls = values
        .iter()
        .map(|i| format!("{}.{:064x}", "a".repeat(64), i))
        .collect();
    Assistant {
        text: String::new(),
        calls,
    }
}
#[test]
fn fresh_memory_and_disk_admit_identically() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    for mut s in [
        Session::memory(binding()),
        Session::open(dir.path(), binding()).unwrap(),
    ] {
        s.apply("ask", begin()).unwrap();
        assert_eq!(s.apply("pair", batch(&[1, 2])), Err(Error::Conflict));
        let first = s.apply("pair", batch(&[1])).unwrap();
        assert!(first.fresh && !first.permits_execution());
        s.recover().unwrap();
        s.apply("other", begin()).unwrap();
        assert_eq!(s.apply("again", batch(&[2])), Err(Error::Conflict));
        assert!(s.since(4).unwrap().is_empty());
        let prior = s.apply("pair", batch(&[1])).unwrap();
        assert_eq!(prior.sequence, first.sequence);
        assert!(!prior.fresh && !prior.permits_execution());
    }
}
#[test]
fn replay_does_not_exempt_later_appends() {
    let earlier = vec![
        Entry {
            sequence: 1,
            op: "q".into(),
            action: begin(),
        },
        Entry {
            sequence: 2,
            op: "old".into(),
            action: batch(&[1, 2]),
        },
        Entry {
            sequence: 3,
            op: "stop".into(),
            action: Interrupt,
        },
    ];
    let mut s = Session::replay(binding(), earlier).unwrap();
    s.apply("new", begin()).unwrap();
    assert_eq!(s.apply("fresh", batch(&[3])), Err(Error::Conflict));
    assert!(s.since(4).unwrap().is_empty());
}

mod disk_limits;
mod key_edges;
mod supplement;
