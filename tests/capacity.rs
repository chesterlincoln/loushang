use loushang::harness::{Binding, Error, SessionDirectory};
use std::{fs, os::unix::fs::PermissionsExt};
#[test]
fn admitting_a_queue_must_not_disable_discovery() {
    let root = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    for n in 0..4094 {
        fs::write(root.path().join(n.to_string()), []).unwrap();
    }
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let mut s = dir
        .create(Binding {
            session: "last".into(),
            model: "local".into(),
            workspace: "lab".into(),
            product: "notes".into(),
        })
        .unwrap();
    let outcome = s.create_inputs().err();
    eprintln!(
        "queue outcome {outcome:?}, {} files",
        fs::read_dir(root.path()).unwrap().count()
    );
    let current = SessionDirectory::scan(root.path()).unwrap();
    assert_eq!(outcome, Some(Error::Capacity));
    s.rename("title", 0, "still usable").unwrap();
    drop(s);
    current
        .prepare_resume(&current.summary("last").unwrap())
        .unwrap()
        .resume()
        .unwrap();
}
