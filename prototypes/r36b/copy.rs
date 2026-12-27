// Design probe only. Included at the end of the isolated edit module.
impl Workspace {
    fn copy_only(&self) -> Result<(), Error> {
        if self.can_check() || self.files().any(|name| self.writable(name)) {
            return Err(Error::Denied);
        }
        Ok(())
    }

    pub fn copy_source(&self, path: &str, cancel: &Cancellation) -> Result<Source, Error> {
        active(cancel)?;
        self.copy_only()?;
        if !self.grants.contains_key(path) {
            return Err(Error::Denied);
        }
        let mut snapshot = self.edit_snapshot(cancel)?;
        let source = Source {
            instance: self.scope,
            path: path.to_owned(),
            text: snapshot.inputs.remove(path).ok_or(Error::Denied)?,
            fingerprint: format!("{:x}", snapshot.version.finalize()),
        };
        active(cancel)?;
        Ok(source)
    }

    pub fn prepare_copy(
        &self,
        source: &Source,
        changes: &[Replacement<'_>],
        cancel: &Cancellation,
    ) -> Result<String, Error> {
        active(cancel)?;
        self.copy_only()?;
        if self.scope != source.instance {
            return Err(Error::Denied);
        }
        let text = apply(source.text(), changes)?;
        active(cancel)?;
        let current = self.edit_snapshot(cancel)?;
        if format!("{:x}", current.version.finalize()) != source.fingerprint {
            return Err(Error::Conflict);
        }
        if current.size - source.text().len() + text.len() > super::TOTAL {
            return Err(Error::Limit);
        }
        active(cancel)?;
        Ok(text)
    }
}
