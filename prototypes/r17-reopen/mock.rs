//! 原型仅在临时 SDK 内装入。此处的比较串不定义正式编码。
use super::*;

fn describe(root: &Pinned) -> Result<String, Error> {
    let meta = root.fd.metadata().map_err(|_| Error::Io)?;
    let born = meta.created().map_err(|_| Error::Io)?;
    Ok(format!(
        "{:?} {:?} {} {born:?}",
        root.path.as_os_str().as_encoded_bytes(),
        identity(&root.fd)?,
        mount(&root.fd)?
    ))
}

impl WorkspaceRoots {
    pub fn registration_stamp(&self) -> Result<String, Error> {
        self.verify()?;
        let mut prior = self
            .0
            .retained
            .iter()
            .map(describe)
            .collect::<Result<Vec<_>, _>>()?;
        prior.sort();
        let data = format!(
            "{}|{}|{prior:?}",
            describe(&self.0.project)?,
            describe(&self.0.state)?
        );
        self.verify()?;
        Ok(format!("mock:{:x}", Sha256::digest(data)))
    }

    pub fn reopen(
        project: impl AsRef<Path>,
        state: impl AsRef<Path>,
        retained: &[&Path],
        stamp: &str,
    ) -> Result<Self, Error> {
        let roots = Self::open(project, state, retained)?;
        if roots.registration_stamp()? != stamp {
            return Err(Error::Conflict);
        }
        Ok(roots)
    }
}
