use loushang::{
    harness::{Action::*, Binding, SessionDirectory, SessionSnapshot, discovery::Grant},
    production::transcript::{Disclosure, Format, Purpose},
};
use std::{
    cell::Cell,
    fs::{self, File},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

// 只演示单个合成用户、已登记的固定来源及一个独占的收件目录。
pub struct Host {
    source: tempfile::TempDir,
    pub out: tempfile::TempDir,
    pub grant: Grant,
    pub release: Cell<Option<Format>>,
}

fn private() -> std::io::Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
}

impl Host {
    pub fn new() -> Result<Self> {
        Ok(Self {
            source: private()?,
            out: private()?,
            grant: Grant {
                product: "coding".into(),
                project: "repo".into(),
                source: "home".into(),
                viewer: "author".into(),
                target: "colleague:report-5".into(),
                generation: 1,
            },
            release: Cell::new(None),
        })
    }

    pub fn record(&self, text: &str) -> Result<()> {
        let mut writer = SessionDirectory::scan(self.source.path())?.create(Binding {
            session: "draft".into(),
            product: "coding".into(),
            workspace: "repo".into(),
            model: "local".into(),
        })?;
        writer.apply(
            "user",
            Begin {
                prompt: text.into(),
            },
        )?;
        writer.apply(
            "request",
            Assistant {
                text: text.into(),
                calls: vec!["edit".into()],
            },
        )?;
        writer.apply(
            "proposal",
            Propose {
                call: "edit".into(),
                summary: text.into(),
                version: "v1".into(),
                expires: 8,
            },
        )?;
        writer.apply(
            "approval",
            Decide {
                proposal: 3,
                approve: true,
                version: "v1".into(),
                now: 1,
            },
        )?;
        writer.apply("stop", Interrupt)?;
        Ok(())
    }

    pub fn view(&self) -> Result<SessionSnapshot> {
        let source = SessionDirectory::scan_checked(self.source.path(), |file| {
            same(self.source.path(), file)
        })?;
        Ok(source.preview(&source.summary("draft")?)?)
    }

    pub fn folder(&self) -> Result<File> {
        Ok(File::open(self.out.path())?)
    }
}

fn same(path: &Path, file: &File) -> bool {
    matches!((fs::metadata(path),file.metadata()),(Ok(a),Ok(b)) if a.dev()==b.dev() && a.ino()==b.ino())
}

impl Disclosure for Host {
    fn allow(
        &self,
        view: &SessionSnapshot,
        format: Format,
        target: &File,
        purpose: Purpose,
    ) -> Option<Grant> {
        let active = purpose == Purpose::Preview || self.release.get() == Some(format);
        (active && same(self.out.path(), target) && view.binding().session == "draft")
            .then(|| self.grant.clone())
    }
}
