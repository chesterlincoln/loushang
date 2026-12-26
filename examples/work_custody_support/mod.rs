//! 临时目录仅模拟已经授权并长期绑定的两处保管位置，不用于真实留存。
use loushang::harnesswork::*;
use std::{
    fs::{self, File},
    os::unix::fs::PermissionsExt,
};
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub fn locations() -> Result<(tempfile::TempDir, File, File)> {
    let root = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let create = |name: &str| -> std::io::Result<File> {
        let path = root.path().join(name);
        fs::create_dir(&path)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
        File::open(path)
    };
    let data = create("data")?;
    let control = create("control")?;
    Ok((root, data, control))
}
pub fn inventory() -> Admission {
    Admission {
        operation: "accept".into(),
        work: WorkId {
            scope: Scope {
                product: "inventory".into(),
                workspace: "warehouse".into(),
            },
            id: "spring-stock".into(),
        },
        target: "audit".into(),
        revision: 1,
        batch: "shelf-9".into(),
        method: "crosscheck".into(),
        method_revision: 1,
        binding: "frozen-count-sheet".into(),
        steps: ["count", "review"]
            .map(|id| Step {
                id: id.into(),
                role: id.into(),
            })
            .to_vec(),
        origins: vec![Origin {
            store: "stock".into(),
            session: "day".into(),
            branch: "main".into(),
        }],
    }
}
