use loushang::{
    harness::{Action, Binding, ForkPoint, Session, SessionDirectory},
    production::transcript::{Format, export},
};
use std::{fs, os::unix::fs::PermissionsExt};
#[test]
fn activity_is_local_and_does_not_reveal_the_archive() {
    let root = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let parent = Binding {
        session: "private".into(),
        product: "test".into(),
        workspace: "home".into(),
        model: "local".into(),
    };
    let mut s = SessionDirectory::scan(root.path())
        .unwrap()
        .create(parent.clone())
        .unwrap();
    s.apply(
        "request",
        Action::Begin {
            prompt: "secret".into(),
        },
    )
    .unwrap();
    drop(s);
    let source = SessionDirectory::scan(root.path()).unwrap();
    let origin = source.summary("private").unwrap();
    let child = source.fork(&origin, ForkPoint::Tip, "copy").unwrap();
    let blank = source
        .create(Binding {
            session: "empty".into(),
            ..parent
        })
        .unwrap();
    let snapshot = |s: &Session| Session::inspect(root.path(), s.binding()).unwrap().unwrap();
    assert_eq!(snapshot(&child).ancestry()[0].entries().len(), 1);
    for format in [Format::Html, Format::JsonLines] {
        assert_eq!(
            export(&snapshot(&child), format),
            export(&snapshot(&blank), format)
        );
    }
}
