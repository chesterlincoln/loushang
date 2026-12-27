use super::{Ancestor, Binding, Error, ForkPoint, Session, SessionDirectory, encode_log, validate};
use crate::harness::SessionSummary;

impl SessionDirectory {
    // 测试接线复用原目录占名和发布。实际 SDK 应把校验收进同一条安装路径。
    pub(in crate::harness) fn fork_visible(
        &self,
        item: &SessionSummary,
        point: ForkPoint,
        id: &str,
    ) -> Result<(), Error> {
        let (_parent, view) = self.prepare_resume(item)?.acquire()?;
        let (binding, ancestry) = view.split_branch(point, id)?;
        self.install_visible(binding, ancestry)
    }

    fn install_visible(&self, binding: Binding, ancestry: Vec<Ancestor>) -> Result<(), Error> {
        let id = &binding.session;
        validate(&binding)?;
        let bytes = encode_log(&binding, &ancestry, &[])?;
        self.verify()?;
        let _reservation = self.reserve_names(id)?;
        self.check_room(bytes.len())?;
        let storage = self.install_reserved(&binding, &bytes, ancestry)?;
        drop(Session::attach(storage, binding, Vec::new(), None)?);
        Ok(())
    }

    // 在目录分配锁内重计候选。已有写者仍由持租约的宿主串行。
    fn check_room(&self, needed: usize) -> Result<(), Error> {
        let fresh = Self::scan(&self.path)?;
        self.verify()?;
        if fresh.ids().len() >= 256 {
            return Err(Error::Capacity);
        }
        let mut left = Self::LOG_BUDGET
            .checked_sub(needed)
            .ok_or(Error::Capacity)? as u64;
        for id in fresh.ids() {
            let file = fresh.candidate(id)?;
            let size = file.metadata().map_err(|_| Error::Io)?.len();
            left = left.checked_sub(size).ok_or(Error::Capacity)?;
        }
        Ok(())
    }
}
