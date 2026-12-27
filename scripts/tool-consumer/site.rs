use loushang::harness::{
    Binding, Entry, Session, SessionDirectory,
    discovery::{Access, Grant, Listing, Visibility, list},
    inputs::Request,
};
use std::{
    fs::File,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
};
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

// 只在自有临时目录中演示。实际宿主用登记租约确认目录和代次。
pub struct Site {
    home: tempfile::TempDir,
    pinned: File,
    pub grant: Grant,
    pub hidden: Option<String>,
    pub stop: std::sync::atomic::AtomicBool,
}

impl Site {
    pub fn new() -> Result<Self> {
        let home = tempfile::Builder::new()
            .permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir()?;
        Ok(Self {
            pinned: File::open(home.path())?,
            home,
            grant: Grant {
                product: "coding".into(),
                project: "repo".into(),
                source: "home".into(),
                viewer: "user".into(),
                target: "local".into(),
                generation: 1,
            },
            hidden: None,
            stop: std::sync::atomic::AtomicBool::new(false),
        })
    }
    pub fn path(&self) -> &Path {
        self.home.path()
    }
    pub fn list(&self) -> Result<Listing> {
        Ok(list(self.path(), &self.grant, self)?)
    }
    pub fn start(&self) -> Result<Session> {
        Ok(SessionDirectory::scan(self.path())?.create(Binding {
            session: "draft".into(),
            product: self.grant.product.clone(),
            workspace: self.grant.project.clone(),
            model: "local".into(),
        })?)
    }
}
impl Access for Site {
    fn current(&self) -> Option<&Grant> {
        Some(&self.grant)
    }
    fn stopped(&self) -> bool {
        self.stop.load(std::sync::atomic::Ordering::Relaxed)
    }
    fn confirm(&self, root: &File) -> bool {
        matches!((self.pinned.metadata(),root.metadata()), (Ok(a),Ok(b)) if a.dev()==b.dev() && a.ino()==b.ino())
    }
    fn visibility(&self, b: &Binding) -> Visibility {
        if self.hidden.as_deref() == Some(&b.session) {
            Visibility::Hidden
        } else {
            Visibility::Inputs
        }
    }
    fn include(&self, _: &Binding, _: &Entry, _: Option<&Request>) -> Option<bool> {
        Some(false)
    }
}
