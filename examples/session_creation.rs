//! A host has already authorized both workspaces and allocated separate IDs.
use loushang::harness::{Binding, Error, SessionDirectory};
use std::{fs::Permissions, os::unix::fs::PermissionsExt};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let home = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()?;
    let source = SessionDirectory::scan(home.path())?;
    for (workspace, id) in [("team-a/book", "draft-a"), ("team-b/book", "draft-b")] {
        let request = Binding {
            session: id.into(),
            product: "notes".into(),
            workspace: workspace.into(),
            model: "local".into(),
        };
        // Inject a duplicate request for this exercise only. After a lost
        // acknowledgement, inspect the original ID without resubmitting.
        drop(source.create(request.clone())?);
        match source.create(request.clone()) {
            Err(Error::Conflict) => {
                let refreshed = SessionDirectory::scan(home.path())?;
                let item = refreshed.summary(id)?;
                if item.binding() != &request {
                    return Err("绑定不符，停止处理".into());
                }
                println!("已占用，修订 {}，须核对原请求才能接管", item.revision());
            }
            Err(e) => return Err(e.into()),
            Ok(_) => return Err("重复创建".into()),
        }
    }
    Ok(())
}
