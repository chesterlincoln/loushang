//! A trusted host owns this disposable private directory and all sessions in it.
//! Device/inode checks here assume no mount changes. A managed host must also
//! validate its original lease, authority, workspace and policy at each step.
use loushang::harness::{Binding, Error, SessionDirectory, State};
use std::{
    fs::{File, Permissions},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
};

fn matches_pin(pin: &File, opened: &File) -> bool {
    match (pin.metadata(), opened.metadata()) {
        (Ok(a), Ok(b)) => (a.dev(), a.ino()) == (b.dev(), b.ino()),
        _ => false,
    }
}

fn demonstrate(path: &Path, confirm: impl Fn(&File) -> bool) -> Result<(), Error> {
    let check = || match File::open(path) {
        Ok(file) if confirm(&file) => Ok(()),
        _ => Err(Error::Stale),
    };
    let expected = Binding {
        session: "catalogue".into(),
        workspace: "library".into(),
        product: "notes".into(),
        model: "offline".into(),
    };
    let source = SessionDirectory::scan_checked(path, &confirm)?;
    check()?;
    let writer = source.create(expected.clone())?;
    check()?;
    drop(writer);

    // Refresh the list explicitly. Never create a replacement on a failed resume.
    let fresh = SessionDirectory::scan_checked(path, &confirm)?;
    resume(&fresh, &expected, check)
}

fn resume(
    source: &SessionDirectory,
    expected: &Binding,
    check: impl Fn() -> Result<(), Error>,
) -> Result<(), Error> {
    check()?;
    let item = source.summary(&expected.session)?;
    check()?;
    let selected = source.prepare_resume(&item)?;
    if selected.snapshot().binding() != expected {
        return Err(Error::Binding);
    }
    check()?;
    let writer = selected.resume()?;
    check()?;
    assert_eq!(writer.state(), &State::Idle);
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    for delegated in [false, true] {
        let home = tempfile::Builder::new()
            .permissions(Permissions::from_mode(0o700))
            .tempdir()?;
        let path = home.path();
        let pin = File::open(path)?;
        if delegated {
            let owner = std::rc::Rc::new(pin);
            let grant = std::rc::Rc::downgrade(&owner);
            let confirm = |file: &File| grant.upgrade().is_some_and(|p| matches_pin(&p, file));
            demonstrate(path, confirm)?;
            drop(owner);
            assert_eq!(
                SessionDirectory::scan_checked(path, confirm).err(),
                Some(Error::Stale)
            );
        } else {
            demonstrate(path, |file| matches_pin(&pin, file))?;
        }
    }
    println!("两种授权方式均已恢复原会话，撤销后拒绝扫描");
    Ok(())
}
