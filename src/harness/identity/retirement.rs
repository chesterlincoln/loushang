use super::during_outage;
use crate::harness::{Binding, Error, SessionDirectory};
use std::{fs::Permissions, os::unix::fs::PermissionsExt};

#[test]
fn retirement_needs_a_new_transaction_only_before_publication() {
    let root = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let scan = || SessionDirectory::scan(root.path()).unwrap();
    let mut writer = scan()
        .create(Binding {
            session: "orders".into(),
            product: "shop".into(),
            workspace: "office".into(),
            model: "local".into(),
        })
        .unwrap();
    let mark = writer.create_inputs().unwrap().checkpoint();
    drop(writer);

    let dir = scan();
    let item = dir.summary("orders").unwrap();
    assert_eq!(
        during_outage(|| dir.retire(&item, "remove", None)),
        Err(Error::Stale)
    );
    let retire = || dir.retire(&item, "remove", Some(&mark));
    assert_eq!(during_outage(retire), Err(Error::Io));
    assert!(scan().retirement("orders").unwrap().is_none());
    let choice = dir.prepare_resume(&item).unwrap();
    assert!(choice.preview_inputs(&mark).unwrap().checkpoint() == mark);

    let receipt = retire().unwrap();
    assert!(receipt.remaining_inputs);
    assert_eq!(during_outage(retire).unwrap(), receipt);
    let settled = during_outage(|| dir.finish_retirement(&receipt)).unwrap();
    assert!(!settled.remaining_inputs);
    assert_eq!(during_outage(retire).unwrap(), settled);
    assert_eq!(scan().retirement("orders").unwrap(), Some(settled));
}
