use super::{Attempt, Book, Error, Id, Input, R};
use crate::harness::model_input::journal::Readback;
use std::collections::BTreeMap;

/// 仅针对一次稳定截点的准备日志观察，不证明发送或完成。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// 有意图，未见对应批次。可能尚未追加，也可能丢失未确认的记录。
    IntentOnly,
    /// 对应准备可见，缺少独立确认。
    Visible,
    /// 对应准备可见且与独立确认一致。
    Confirmed,
}

impl Book {
    /// 核对每条已登记来源的完整原链，结果逐项对应本册当前 [Self::attempts]。
    ///
    /// 宿主先排除写者，按总预算检查所有根目录，逐条从可信下界取件。
    /// 不能承担全部快照时应停止并保留未知，禁止仅按部分成功项交接。
    pub fn audit(&self, logs: &[(Id, &Readback)]) -> R<Vec<Status>> {
        if logs.len() != self.index.latest.len() {
            return Err(Error::Evidence);
        }
        let mut sources = BTreeMap::new();
        for &(source, log) in logs {
            let &i = self.index.latest.get(&source).ok_or(Error::Evidence)?;
            if log.observed().count > self.rows[i].before.count + 1
                || sources.insert(source, log).is_some()
            {
                return Err(Error::Evidence);
            }
        }
        self.rows
            .iter()
            .map(|row| {
                let log = sources.get(&row.sample.source).ok_or(Error::Evidence)?;
                row.observe(log)
            })
            .collect()
    }
}
impl Attempt {
    fn observe(&self, log: &Readback) -> R<Status> {
        if log.position(self.before.count) != Some(self.before) {
            return Err(Error::Evidence);
        }
        let Some(at) = log.position(self.before.count + 1) else {
            return if self.at.is_none() {
                Ok(Status::IntentOnly)
            } else {
                Err(Error::Evidence)
            };
        };
        let snapshot = log.read(at).map_err(|_| Error::Evidence)?;
        if self.at.is_some_and(|known| known != at)
            || snapshot.site() != self.sample.site.id()
            || self.input != Input::from(snapshot.input())
        {
            return Err(Error::Evidence);
        }
        Ok(if self.at.is_some() {
            Status::Confirmed
        } else {
            Status::Visible
        })
    }
}
