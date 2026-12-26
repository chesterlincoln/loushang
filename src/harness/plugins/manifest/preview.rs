use super::super::{MAX_PACKAGES, Registry};
use super::{Candidate, Error};
use std::collections::BTreeMap;

impl Registry {
    /// 仅预检完整目标集，忽略当前安装状态，不修改会话。
    ///
    /// 显式传入所有保留项及依赖。最多 64 包。每步优先取就绪包中 ID 最小者。
    /// 返回值仅用于检查，不能据此授权、启动或逐项发布。
    pub fn preview<'a>(&self, selected: &'a [Candidate]) -> Result<Vec<&'a Candidate>, Error> {
        Ok(self
            .order(selected)?
            .into_iter()
            .map(|index| &selected[index])
            .collect())
    }

    // 预览、声明发布和实例装配共同使用这份原输入下标顺序。
    pub(in crate::harness::plugins) fn order(
        &self,
        selected: &[Candidate],
    ) -> Result<Vec<usize>, Error> {
        if selected.len() > MAX_PACKAGES {
            return Err(Error::PackageLimit);
        }
        let mut ids = BTreeMap::new();
        let mut sources = BTreeMap::new();
        let mut names = BTreeMap::new();
        for (i, p) in selected.iter().enumerate() {
            if let Some(first) = sources.insert(p.source(), i) {
                return Err(Error::DuplicateSource(first, i));
            }
            if let Some(first) = ids.insert(&p.revision.id, i) {
                return Err(Error::DuplicateId(first, i));
            }
            for (j, c) in p.contributions().iter().enumerate() {
                if !self.published.contains(&c.operation) {
                    return Err(Error::UnknownOperation(i, j));
                }
                if self.published.contains(&c.name) {
                    return Err(Error::ReservedName(i, j));
                }
                if let Some(first) = names.insert(&c.name, (i, j)) {
                    return Err(Error::NameConflict(first, (i, j)));
                }
            }
        }
        for (i, p) in selected.iter().enumerate() {
            for (j, d) in p.dependencies().iter().enumerate() {
                if !ids.contains_key(d) {
                    return Err(Error::Missing(i, j));
                }
            }
        }
        let mut order = Vec::new();
        while !ids.is_empty() {
            if let Some((&id, &i)) = ids.iter().find(|&(_, &i)| {
                selected[i]
                    .dependencies()
                    .iter()
                    .all(|d| !ids.contains_key(d))
            }) {
                order.push(i);
                ids.remove(id);
            } else {
                // 每个剩余点都有剩余出边。沿边找第一处重复，只报告环内的点。
                let mut path = Vec::new();
                let mut current = ids.values().next().copied();
                while let Some(i) = current {
                    if let Some(start) = path.iter().position(|&x| x == i) {
                        path.push(i);
                        return Err(Error::Cycle(path[start..].to_vec()));
                    }
                    path.push(i);
                    current = selected[i]
                        .dependencies()
                        .iter()
                        .find_map(|d| ids.get(d).copied());
                }
                return Err(Error::Schema);
            }
        }
        Ok(order)
    }
}
