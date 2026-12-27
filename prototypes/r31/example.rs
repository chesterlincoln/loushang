use tools::{Change, Error, Registration, Selection};

fn main() -> Result<(), Error> {
    let mut session = Selection::new(&["read", "write"])?;
    let rows = ["read", "list", "write"].map(|name| Registration {
        name: name.into(),
        source: "local".into(),
        allowed: name != "write",
    });
    let start = session.publish(&session.view(), &rows)?;
    let picked = session.edit(&start, Change::Only(&["list", "write"]))?;
    assert_eq!(picked.active(), ["list"]);
    assert_eq!(
        session.edit(&start, Change::ResetAll).err(),
        Some(Error::Stale)
    );
    let reset = session.edit(&picked, Change::ResetAll)?;
    assert_eq!(reset.active(), ["read"]);
    assert_eq!(reset.allowed(), ["read", "list"]);
    Ok(())
}
