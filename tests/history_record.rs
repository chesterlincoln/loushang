use loushang::harness::{Binding, Error, HistoryCheckpoint, Session, SessionDirectory};
use std::{fs::Permissions, os::unix::fs::PermissionsExt};

#[test]
fn progress_is_a_versioned_record_not_another_copy_of_the_work() {
    let dir = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let binding = Binding {
        session: "inventory".into(),
        workspace: "workroom".into(),
        product: "catalog".into(),
        model: "offline".into(),
    };
    let mut writer = SessionDirectory::scan(dir.path())
        .unwrap()
        .create(binding.clone())
        .unwrap();
    writer.rename("title", 0, "private title").unwrap();
    drop(writer);
    let snapshot = Session::inspect(dir.path(), &binding).unwrap().unwrap();
    let original = snapshot.history_checkpoint(1).unwrap();
    let bytes = serde_json::to_vec(&original).unwrap();
    // Pinned outside the SDK using the v1 binding, empty ancestry and first rename.
    let known: HistoryCheckpoint = serde_json::from_str(
        r#"{"format":1,"through":1,"digest":[32,160,150,179,163,202,118,236,186,246,104,22,90,155,251,62,26,255,82,1,150,9,145,171,210,47,82,127,250,6,159,231]}"#,
    ).unwrap();
    assert!(snapshot.since_checkpoint(&known).unwrap().is_empty());
    let pilot: HistoryCheckpoint = serde_json::from_str(
        r#"{"format":1,"through":1,"digest":[158,65,138,230,189,120,9,10,137,110,55,92,192,208,139,47,199,199,54,125,13,109,217,7,16,7,186,29,143,70,134,145]}"#,
    ).unwrap();
    assert_eq!(snapshot.since_checkpoint(&pilot), Err(Error::Stale));
    let fields: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(fields.as_object().unwrap().len(), 3);
    assert_eq!(fields["format"], 1);
    assert_eq!(fields["through"], 1);
    assert_eq!(fields["digest"].as_array().unwrap().len(), 32);
    assert!(bytes.len() < 200);
    for secret in ["inventory", "workroom", "catalog", "offline", "title"] {
        assert!(!std::str::from_utf8(&bytes).unwrap().contains(secret));
    }
    let saved: HistoryCheckpoint = serde_json::from_slice(&bytes).unwrap();
    assert!(saved == original);
    assert_eq!(saved.revision(), 1);
    assert!(snapshot.since_checkpoint(&saved).unwrap().is_empty());

    // Structurally valid evidence may still describe the wrong prefix.
    let mut wrong = fields.clone();
    let first = fields["digest"][0].as_u64().unwrap();
    wrong["digest"][0] = (first ^ 1).into();
    let mut too_far = fields.clone();
    too_far["through"] = u64::MAX.into();
    let mut earlier = fields;
    earlier["through"] = 0.into();
    for record in [wrong, too_far, earlier] {
        let known: HistoryCheckpoint = serde_json::from_value(record).unwrap();
        assert_eq!(snapshot.since_checkpoint(&known), Err(Error::Stale));
    }
}

#[test]
fn malformed_or_unsupported_records_cannot_be_loaded_as_a_known_checkpoint() {
    let d = serde_json::to_string(&[0_u8; 32]).unwrap();
    for body in [
        format!(r#"{{"format":2,"through":0,"digest":{d}}}"#),
        format!(r#"{{"format":1,"through":0,"digest":{d},"extra":0}}"#),
        format!(r#"{{"format":1,"through":0,"through":0,"digest":{d}}}"#),
        format!(r#"{{"format":1,"digest":{d}}}"#),
        format!(r#"{{"format":1,"through":-1,"digest":{d}}}"#),
        format!("[1,0,{d}]"),
        format!(r#"{{"format":1.0,"through":0,"digest":{d}}}"#),
        format!(r#"{{"format":1,"through":0,"digest":{d},"digest":{d}}}"#),
        r#"{"format":1,"through":0,"digest":[0]}"#.to_owned(),
    ] {
        assert!(
            serde_json::from_str::<HistoryCheckpoint>(&body).is_err(),
            "{body}"
        );
    }
}
