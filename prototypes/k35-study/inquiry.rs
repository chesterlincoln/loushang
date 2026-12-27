//! 临时装配。仅受信宿主可持有 Inquiry，模型只见当次发布的 Product。
use super::{Search, failure, problem};
use crate::{
    agent::Failure,
    ai::{Tool, ToolCall},
    harness::{
        governance::{Outcome, Product, Request},
        plugins::Registry,
    },
    hosting::{
        Cancellation, Error, Grant,
        discovery::{Found, Lines, Report},
    },
    production::coding::{
        project::{Profile, Project},
        study::{Study, Window},
    },
};
use std::{
    cell::Cell,
    ops::RangeInclusive,
    sync::{Arc, Weak},
};
use uuid::Uuid;

const SCAN: usize = 16 * 1024 * 1024;
const BODY: usize = 256 * 1024;
const WHOLE: usize = BODY + 1;
const SEARCH: [&str; 3] = ["ls", "find", "grep"];

/// 一个任务跨两次静态发布，预算与已接收报告归宿主保管。
pub struct Inquiry<'a> {
    search: Search<'a>,
    active: Weak<Report>,
    bytes: Cell<usize>,
}

impl Project {
    /// 整树查找须事先获批，bytes 是项目正文累计上限，不含会话和历史。
    pub fn inquiry(
        &self,
        tree: &str,
        extensions: &[&str],
        stop: &Cancellation,
        bytes: usize,
    ) -> Result<Inquiry<'_>, Error> {
        Ok(Inquiry {
            search: self.search(tree, extensions, stop)?,
            active: Weak::new(),
            bytes: Cell::new(bytes),
        })
    }
}

fn spend(balance: &Cell<usize>, cost: usize) -> Result<(), Error> {
    balance.set(balance.get().checked_sub(cost).ok_or(Error::Limit)?);
    Ok(())
}

impl Inquiry<'_> {
    pub fn remaining(&self) -> usize {
        self.bytes.get()
    }

    /// 用已提交成功观察里的 id 取一次原报告。只认可最近接收的一份。
    pub fn accept(&mut self, id: &str) -> Result<Arc<Report>, Error> {
        let report = Arc::new(self.search.take_report(id)?);
        self.active = Arc::downgrade(&report);
        Ok(report)
    }

    fn check(&self, file: &Found) -> Result<(), Error> {
        self.search.check()?;
        let report = self.active.upgrade().ok_or(Error::Conflict)?;
        if report.files().iter().any(|f| std::ptr::eq(f, file)) {
            Ok(())
        } else {
            Err(Error::Conflict)
        }
    }

    /// 本地核密，不授予外发权。保留原报告，不从路径重建候选。
    pub fn preview(&self, file: &Found, span: RangeInclusive<usize>) -> Result<Lines, Error> {
        self.check(file)?;
        spend(&self.bytes, BODY)?;
        let lines = self
            .search
            .discovery()
            .read_lines(file, span, &self.search.stop)?;
        self.search.check()?;
        Ok(lines)
    }

    fn begin(&mut self) -> Result<(), Error> {
        self.search.check()?;
        *self.search.latest.get_mut().map_err(|_| Error::Io)? = None;
        Ok(())
    }

    /// 新代次清除未接收的报告和旧游标。保留既已核准的只读来源。
    pub fn locate(&mut self) -> Result<impl Product + '_, Error> {
        self.begin()?;
        Ok(Batch::new(&self.search, &mut self.bytes, None))
    }

    fn reserve(&self, windows: &[Window<'_>], count: usize) -> Result<(), Error> {
        if windows.len() > 8 || count > 64 {
            return Err(Error::Limit);
        }
        for window in windows {
            self.check(window.file)?;
        }
        spend(&self.bytes, BODY * windows.len() + WHOLE * count)
    }

    /// 只发布新核准的行段，可追加独立只读文件和读别名。
    pub fn select<'s>(
        &'s mut self,
        windows: &[Window<'s>],
        files: Option<(&[Grant], Registry)>,
    ) -> Result<impl Product + 's, Error> {
        self.begin()?;
        let count = files.as_ref().map_or(0, |(grants, _)| grants.len());
        self.reserve(windows, count)?;
        let mut study = self.search.scope.select(windows, &self.search.stop)?;
        if let Some((grants, plugins)) = files {
            study = add_files(study, grants, plugins)?;
        }
        self.search.check()?;
        Ok(Batch::new(&self.search, &mut self.bytes, Some(study)))
    }
}
fn add_files<'a>(
    study: Study<'a>,
    grants: &[Grant],
    plugins: Registry,
) -> Result<Study<'a>, Error> {
    if grants.iter().any(|g| g.writable) {
        return Err(Error::Denied);
    }
    let product = study.with_files(Profile::ReadOnly, grants, grants.to_vec(), plugins)?;
    let tools = product.tools();
    if tools.iter().any(|t| SEARCH.contains(&t.name.as_str())) {
        return Err(Error::Denied);
    }
    if tools.len() + SEARCH.len() > 128 {
        return Err(Error::Limit);
    }
    Ok(product)
}

struct Batch<'a> {
    search: &'a Search<'a>,
    bytes: &'a mut Cell<usize>,
    study: Option<Study<'a>>,
    revision: Uuid,
}
impl<'a> Batch<'a> {
    fn new(search: &'a Search<'a>, bytes: &'a mut Cell<usize>, study: Option<Study<'a>>) -> Self {
        Self {
            search,
            bytes,
            study,
            revision: Uuid::new_v4(),
        }
    }
    fn observe(&self, c: &ToolCall) -> Request {
        let target: &dyn Product = if SEARCH.contains(&c.name.as_str()) {
            self.search
        } else if let Some(s) = &self.study {
            s
        } else {
            return Request::Observed(problem("name", "仅使用已发布工具"));
        };
        let cost = match c.name.as_str() {
            "grep" if c.arguments["cursor"] == "" => SCAN,
            "grep" | "ls" | "find" => 0,
            "read_lines" => BODY,
            _ => WHOLE,
        };
        if spend(self.bytes, cost).is_err() {
            return Request::Observed(problem("read_limit", "本地读取额度不足，请停止并联系宿主"));
        }
        target.inspect(c)
    }
}
#[async_trait::async_trait]
impl Product for Batch<'_> {
    fn revision(&self) -> String {
        format!("inquiry.v1/{}", self.revision)
    }
    fn tools(&self) -> Vec<Tool> {
        let mut tools = self.search.tools();
        if let Some(s) = &self.study {
            tools.extend(s.tools());
        }
        tools
    }
    fn instructions(&self) -> String {
        let mut prompt = self.search.instructions();
        if let Some(s) = &self.study {
            prompt = prompt.replace("范围见末行", "范围见下一行");
            prompt.push_str(
                "\n检索范围见上一行。新命中不增加原文许可，不把旧片段清单视为新命中的当前版本。\n",
            );
            prompt.push_str(&s.instructions());
        }
        prompt
    }
    fn inspect(&self, c: &ToolCall) -> Request {
        if let Err(e) = self.search.check() {
            return Request::Observed(failure(e));
        }
        let outcome = self.observe(c);
        self.search
            .check()
            .map_or_else(|e| Request::Observed(failure(e)), |()| outcome)
    }
    async fn perform(
        &mut self,
        _: &ToolCall,
        _: &str,
        _: &Cancellation,
    ) -> Result<Outcome, Failure> {
        Err(Failure::Policy)
    }
}
