// Construct deterministic JSON fixtures for format and locator tests only.
// Only a trusted host can establish the origin and the actual write result.
use loushang::harness::{Action, Binding, Error, ReplyAnchor, Session, SessionSnapshot};
use serde_json::json;
use std::{fs::Permissions, os::unix::fs::PermissionsExt};
const OP: &str = "67891012-3456-4abc-b123-000000000001";
type Test<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn binding() -> Binding {
    Binding {
        session: "draft".into(),
        product: "library".into(),
        workspace: "desk".into(),
        model: "local".into(),
    }
}

fn answer() -> Action {
    Action::Assistant {
        text: "review".into(),
        calls: vec![],
    }
}

fn private_directory() -> std::io::Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
}

fn history(prompt: &str, actions: Vec<(&str, Action)>) -> Test<SessionSnapshot> {
    let root = private_directory()?;
    let mut writer = Session::open(root.path(), binding())?;
    writer.apply(
        "user/one",
        Action::Begin {
            prompt: prompt.into(),
        },
    )?;
    for (op, action) in actions {
        writer.apply(op, action)?;
    }
    Session::inspect(root.path(), &binding())?.ok_or_else(|| "missing snapshot".into())
}

fn fixture() -> Test<ReplyAnchor> {
    let prefix = history("list", vec![])?.history_checkpoint(1)?;
    Ok(serde_json::from_value(
        json!({"format":1,"operation":OP,"prefix":prefix}),
    )?)
}

#[test]
fn match_only_at_the_original_boundary() -> Test {
    let known = fixture()?;
    let matched = history("list", vec![(OP, answer()), ("another", answer())])?;
    let found = known.locate(&matched)?.ok_or("missing reply")?;
    assert!(std::ptr::eq(found, &matched.since(1)?[0]));
    assert_eq!(found.op, OP);
    assert_eq!(found.sequence, 2);
    assert_eq!(known.head(), 1);
    for other in [
        history("different", vec![(OP, answer())])?,
        history("list", vec![("other", answer())])?,
        history("list", vec![("first", answer()), (OP, answer())])?,
    ] {
        assert_eq!(known.locate(&other), Err(Error::Stale));
    }
    Ok(())
}

fn finish() -> Action {
    Action::Finish {
        success: false,
        reason: "cancelled".into(),
    }
}

#[test]
fn absence_cannot_hide_reuse_in_a_later_turn() -> Test {
    let known = fixture()?;
    assert_eq!(known.locate(&history("list", vec![])?), Ok(None));
    assert_eq!(
        known.locate(&history("list", vec![("close", finish())])?),
        Ok(None)
    );
    let wrong_kind = history("list", vec![(OP, finish())])?;
    assert_eq!(known.locate(&wrong_kind), Err(Error::Stale));
    let next = Action::Begin {
        prompt: "list".into(),
    };
    let late = history(
        "list",
        vec![("close", finish()), ("user/two", next), (OP, answer())],
    )?;
    assert_eq!(known.locate(&late), Err(Error::Stale));
    Ok(())
}

#[test]
fn strict_object_requires_an_original_sampling_position() -> Test {
    let saved = fixture()?;
    let bytes = serde_json::to_vec(&saved)?;
    assert!(serde_json::from_slice::<ReplyAnchor>(&bytes)? == saved);
    let sample = serde_json::to_value(saved)?;
    assert_eq!(sample["format"], 1);
    assert_eq!(sample["operation"], OP);
    assert_eq!(sample.as_object().unwrap().len(), 3);
    let prefix = sample["prefix"].clone();
    assert_eq!(prefix["through"], 1);
    let zero = history("list", vec![])?.history_checkpoint(0)?;
    for invalid in [
        json!([1, prefix, OP]),
        json!({"format":1,"operation":OP}),
        json!({"format":1,"operation":OP,"prefix":zero}),
        json!({"format":2,"operation":OP,"prefix":prefix}),
        json!({"format":1,"operation":OP,"prefix":prefix,"ext":true}),
    ] {
        assert!(serde_json::from_value::<ReplyAnchor>(invalid).is_err());
    }
    let duplicate = format!(r#"{{"format":1,"operation":"{OP}","prefix":{prefix},"format":1}}"#);
    assert!(serde_json::from_str::<ReplyAnchor>(&duplicate).is_err());
    Ok(())
}

#[test]
fn noncanonical_operations_are_rejected() -> Test {
    let mut sample = serde_json::to_value(fixture()?)?;
    for op in [
        OP.replace('-', ""),
        OP.to_uppercase(),
        OP.replace("4abc", "5abc"),
        OP.replace("b123", "1123"),
        "".into(),
        "user/one".into(),
    ] {
        sample["operation"] = op.into();
        assert!(serde_json::from_value::<ReplyAnchor>(sample.clone()).is_err());
    }
    Ok(())
}

#[test]
fn an_anchor_locates_but_does_not_authenticate_the_writer_or_reply() -> Test {
    let known = fixture()?;
    let original = history("list", vec![(OP, answer())])?;
    let different = Action::Assistant {
        text: "other".into(),
        calls: vec![],
    };
    let copy = history("list", vec![(OP, different)])?;
    let a = known.locate(&original)?.ok_or("missing original")?;
    let b = known.locate(&copy)?.ok_or("missing copy")?;
    assert_ne!(a.action, b.action);
    let verified = original.history_checkpoint(2)?;
    assert_eq!(copy.since_checkpoint(&verified), Err(Error::Stale));
    Ok(())
}

fn create_parent(root: &std::path::Path, title: &str) -> Test {
    let mut draft = loushang::harness::SessionDirectory::scan(root)?.create(binding())?;
    draft.rename("name", 0, title)?;
    Ok(())
}

fn selection(ancestor: &str, name: &str, begin: bool) -> Test<SessionSnapshot> {
    use loushang::harness::{ForkPoint, SessionDirectory};
    let root = private_directory()?;
    create_parent(root.path(), ancestor)?;
    let directory = SessionDirectory::scan(root.path())?;
    let mut branch = directory.fork(&directory.summary("draft")?, ForkPoint::Tip, name)?;
    if begin {
        branch.apply(
            "question",
            Action::Begin {
                prompt: "list".into(),
            },
        )?;
    }
    Session::inspect(root.path(), branch.binding())?.ok_or_else(|| "missing branch".into())
}

#[test]
fn selection_must_cover_the_same_binding_ancestor_and_prefix() -> Test {
    let original = selection("first", "review", true)?;
    let prefix = original.history_checkpoint(1)?;
    let known: ReplyAnchor =
        serde_json::from_value(json!({"format":1,"operation":OP,"prefix":prefix}))?;
    assert_eq!(known.locate(&original), Ok(None));
    for changed in [
        selection("first", "other", true)?,
        selection("revised", "review", true)?,
        selection("first", "review", false)?,
    ] {
        assert_eq!(known.locate(&changed), Err(Error::Stale));
    }
    Ok(())
}

#[test]
fn selection_rejects_repeated_members_inside_the_prefix() -> Test {
    let bytes = serde_json::to_string(&fixture()?)?;
    let twice = bytes.replace(r#""through":1"#, r#""through":1,"through":1"#);
    assert_ne!(bytes, twice);
    assert!(serde_json::from_str::<ReplyAnchor>(&twice).is_err());
    Ok(())
}
