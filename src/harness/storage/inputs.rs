//! The queue has one independent file under the session writer lock.
use super::*;
// 64 worst-case escaped payloads use 1.5 MiB. The remaining 512 KiB
// covers the binding, 128 records of metadata and all withdrawal IDs.
const INPUT_LIMIT: usize = 2 * 1024 * 1024;
impl Storage {
    pub(in crate::harness) fn reserve_input_name(
        &self,
        writer_lost: &mut bool,
    ) -> Result<impl Drop + use<>, Error> {
        admission::reserve(&self.dir, 1, |_| {
            self.verify().inspect_err(|_| *writer_lost = true)
        })
    }

    pub(in crate::harness) fn read_inputs(&self) -> Result<Option<Vec<u8>>, Error> {
        // Caller has verified the writer before accessing the pinned directory.
        let path = self.path.with_extension("inputs");
        let name = path.file_name().and_then(|n| n.to_str()).ok_or(Error::Io)?;
        read_queue(&self.dir, name)
    }

    pub(in crate::harness) fn replace_inputs(
        &self,
        expected: Option<&[u8]>,
        bytes: &[u8],
    ) -> Result<(), Error> {
        if bytes.len() > INPUT_LIMIT {
            return Err(Error::Capacity);
        }
        let path = self.path.with_extension("inputs");
        let tmp = stage_bytes(path.parent().ok_or(Error::Io)?, bytes)?;
        self.check_inputs(expected, Error::Stale)?;
        self.publish_inputs(&path, tmp, expected.is_none())?;
        self.check_inputs(Some(bytes), Error::Io)?;
        #[cfg(test)]
        if expected.is_none() {
            admission::pause(admission::Stage::Verified);
        }
        Ok(())
    }

    fn check_inputs(&self, expected: Option<&[u8]>, mismatch: Error) -> Result<(), Error> {
        self.verify()?;
        if self.read_inputs()?.as_deref() != expected {
            return Err(mismatch);
        }
        Ok(())
    }

    fn publish_inputs(
        &self,
        path: &Path,
        tmp: tempfile::NamedTempFile,
        create: bool,
    ) -> Result<(), Error> {
        if create {
            #[cfg(test)]
            admission::pause(admission::Stage::Before);
            tmp.persist_noclobber(path).map_err(|_| Error::Io)?;
        } else {
            tmp.persist(path).map_err(|_| Error::Io)?;
        }
        #[cfg(test)]
        self.input_faults(path)?;
        self.dir.sync_all().map_err(|_| Error::Io)
    }

    #[cfg(test)]
    fn input_faults(&self, path: &Path) -> Result<(), Error> {
        if self.replace_after_publish {
            let mut replacement = tempfile::NamedTempFile::new_in(path.parent().ok_or(Error::Io)?)
                .map_err(|_| Error::Io)?;
            replacement.write_all(b"replaced").map_err(|_| Error::Io)?;
            replacement.persist(path).map_err(|_| Error::Io)?;
        }
        if self.fail_sync {
            return Err(Error::Io);
        }
        Ok(())
    }
}

pub(super) fn read_queue(dir: &File, name: &str) -> Result<Option<Vec<u8>>, Error> {
    let Some(file) = existing(dir, name)? else {
        return Ok(None);
    };
    safe(&file, false)?;
    let mut bytes = Vec::new();
    file.take(INPUT_LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Io)?;
    if bytes.len() > INPUT_LIMIT {
        return Err(Error::Capacity);
    }
    Ok(Some(bytes))
}
