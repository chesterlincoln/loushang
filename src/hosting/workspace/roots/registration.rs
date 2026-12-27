//! Restore a trusted host's selection before opening any project input.
use super::{AtFlags, Error, Path, Pinned, StatxFlags, WorkspaceRoots, hash, identity, statx};
use sha2::{Digest, Sha256};
use std::os::unix::ffi::OsStrExt;

impl WorkspaceRoots {
    /// Opaque local comparison value for the host's private registration record.
    ///
    /// Requires stable mounts and reliable directory birth times. An equal stamp
    /// does not prove uninterrupted custody, or restore any prior authorization.
    pub fn registration_stamp(&self) -> Result<String, Error> {
        self.verify()?;
        let mut stamp = Sha256::new();
        stamp.update(b"loushang:workspace-roots:v1\0");
        self.0.project.record(&mut stamp)?;
        self.0.state.record(&mut stamp)?;
        let mut retained = self.0.retained.iter().collect::<Vec<_>>();
        retained.sort_unstable_by_key(|dir| &dir.path);
        for dir in retained {
            dir.record(&mut stamp)?;
        }
        self.verify()?;
        Ok(format!("roots-v1:{:x}", stamp.finalize()))
    }

    /// Open an existing registered selection without creating directories.
    ///
    /// The trusted host must first check that its registration is current and
    /// covers every protected location. Never fall back to open on a mismatch.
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

impl Pinned {
    // Fixed-width numbers follow a length-prefixed path. The first two records
    // are positional (project, active), the rest form an unordered protected set.
    fn record(&self, stamp: &mut Sha256) -> Result<(), Error> {
        let fields = StatxFlags::MNT_ID | StatxFlags::BTIME;
        let stat = statx(&self.fd, "", AtFlags::EMPTY_PATH, fields).map_err(|_| Error::Io)?;
        if stat.stx_mask & fields.bits() != fields.bits() {
            return Err(Error::Io);
        }
        let (device, inode) = identity(&self.fd)?;
        hash(stamp, self.path.as_os_str().as_bytes());
        stamp.update(device.to_be_bytes());
        stamp.update(inode.to_be_bytes());
        stamp.update(stat.stx_mnt_id.to_be_bytes());
        stamp.update(stat.stx_btime.tv_sec.to_be_bytes());
        stamp.update(stat.stx_btime.tv_nsec.to_be_bytes());
        Ok(())
    }
}
