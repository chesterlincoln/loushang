//! 受信本机启动器保管登记、授权和原报告。一次只服务一个前台终端。
mod view;
use loushang::{
    hosting::{
        Cancellation, Error, WorkspaceRoots,
        discovery::{Discovery, Found, Query, Report},
    },
    local::{Registration, Visit},
    production::coding::project::Project,
};
use std::{
    env,
    io::{self, IsTerminal},
    path::Path,
};
use view::{Result, show};

const PAGE: usize = 8;
const ROWS: usize = 6;
const SETUP: &str = "请在受信环境设置 LOUSHANG_PRIVATE_ROOTS，列齐私有目录。";

fn explain(error: Error) -> &'static str {
    match error {
        Error::Limit => "超出限额，请缩小目录或后缀范围。",
        Error::Conflict => "项目或文件已变化，请核对后重新打开。",
        Error::Denied => "无法读取，请检查目录、权限、私有区隔离和文件格式。",
        _ => "无法核实本地读取，请检查文件系统后重试。",
    }
}

fn register(root: &Path) -> Result<Registration> {
    let config = env::var_os("LOUSHANG_PRIVATE_ROOTS").ok_or(SETUP)?;
    let paths: Vec<_> = env::split_paths(&config).take(9).collect();
    let (state, retained) = paths.split_first().ok_or(SETUP)?;
    if paths.len() > 8 || paths.iter().any(|p| !p.is_absolute()) {
        return Err(SETUP);
    }
    let protected: Vec<_> = retained.iter().map(|p| p.as_path()).collect();
    let project = std::path::absolute(root).map_err(|_| "无法定位项目目录。")?;
    Registration::open(&project, state, &protected).map_err(explain)
}

fn require_terminal() -> Result<()> {
    use rustix::fs::{OFlags, fcntl_getfl};
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("请在本机交互终端打开，不支持重定向。");
    }
    // 标准流可能把无效方向解释为空输入或静默丢弃输出。
    let mode = fcntl_getfl(io::stdin()).map_err(|_| "无法核实输入终端。")?;
    if !matches!(mode & OFlags::RWMODE, OFlags::RDONLY | OFlags::RDWR) {
        return Err("输入失败，请检查终端。");
    }
    let mode = fcntl_getfl(io::stdout()).map_err(|_| "无法核实显示终端。")?;
    if !matches!(mode & OFlags::RWMODE, OFlags::WRONLY | OFlags::RDWR) {
        return Err("显示失败，请检查终端。");
    }
    same_terminal()
}

fn same_terminal() -> Result<()> {
    use rustix::fs::{fstat, makedev};

    const MISMATCH: &str = "请在同一终端输入并查看内容。";
    let input = fstat(io::stdin()).map_err(|_| MISMATCH)?;
    let output = fstat(io::stdout()).map_err(|_| MISMATCH)?;
    // Linux 的 ptmx 复用设备可以给不同主端返回相同的节点标识。
    if input.st_rdev == makedev(5, 2)
        || (input.st_dev, input.st_ino, input.st_rdev)
            != (output.st_dev, output.st_ino, output.st_rdev)
    {
        return Err(MISMATCH);
    }
    Ok(())
}

pub(super) fn run(root: &Path, tree: &str, ext: &[String]) -> super::Result<()> {
    require_terminal()?;
    if tree.len() > 512 || ext.len() > 16 || ext.iter().any(|s| s.len() > 16) {
        return Err(explain(Error::Limit).into());
    }
    browse(register(root)?, tree, ext)
}

fn browse(mut entry: Registration, tree: &str, ext: &[String]) -> super::Result<()> {
    loop {
        let visit = entry.visit();
        let outcome = enter(&mut entry, visit, tree, ext);
        entry = retire(entry, visit)?;
        if !outcome? {
            show("已关闭。未删除历史。")?;
            return Ok(());
        }
        entry.reopen(visit).map_err(explain)?;
    }
}

// 仅前台读取，正常路径的全部读取者都在 enter 返回前释放。
// 如果这条不变量失效，保留所有者至主程序报告失败。不得重开或改报成功。
fn retire(
    mut entry: Registration,
    visit: Visit,
) -> std::result::Result<Registration, Box<Unclosed>> {
    match entry.close(visit) {
        Ok(()) => Ok(entry),
        Err(reason) => Err(Box::new(Unclosed { entry, reason })),
    }
}

struct Unclosed {
    entry: Registration,
    reason: Error,
}

impl std::fmt::Display for Unclosed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self.reason {
            Error::Busy => "仍有读取者，关闭未确认。请核实原任务。",
            _ => "关闭结果未知。请核实原登记，不要重新进入。",
        };
        f.write_str(message)
    }
}

impl std::fmt::Debug for Unclosed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Unclosed")
            .field("project", &self.entry.visit().project())
            .field("reason", &self.reason)
            .finish()
    }
}

impl std::error::Error for Unclosed {}

// 本机受信用户选择目录允许核实和显示项目位置，不包括枚举。
fn location(roots: &WorkspaceRoots) -> std::result::Result<String, Error> {
    Ok(roots
        .project_path()?
        .to_str()
        .ok_or(Error::Denied)?
        .to_owned())
}

fn enter(entry: &mut Registration, visit: Visit, tree: &str, ext: &[String]) -> Result<bool> {
    let name = entry
        .with_roots(visit, || true, location)
        .map_err(explain)?;
    if !view::confirm(&name, tree, ext)? {
        return Ok(false);
    }
    let mut grant = Approved { entry, visit };
    let suffixes: Vec<_> = ext.iter().map(String::as_str).collect();
    let scope =
        grant.read(|roots| Project::open(roots, "查找项目文件")?.analysis(tree, &suffixes))?;
    grant.interact(&scope)
}

struct Approved<'a> {
    entry: &'a mut Registration,
    visit: Visit,
}

impl Approved<'_> {
    // 一个主体在串行终端内批准一次进入，退出或重开即销毁此授权。
    fn read<T>(
        &mut self,
        f: impl FnOnce(&WorkspaceRoots) -> std::result::Result<T, Error>,
    ) -> Result<T> {
        let current = self.entry.visit();
        self.entry
            .with_roots(self.visit, || current == self.visit, f)
            .map_err(explain)
    }

    fn search(&mut self, source: &Discovery, query: Query<'_>) -> Result<Page> {
        let report = self.read(|_| source.inspect(query, &Cancellation::new()))?;
        Ok(Page::new(report))
    }

    fn interact(&mut self, source: &Discovery) -> Result<bool> {
        let mut page = self.search(source, Query::List)?;
        page.display()?;
        loop {
            match view::prompt()?.as_str() {
                "q" => return Ok(false),
                "r" => return Ok(true),
                input => self.apply(source, &mut page, input)?,
            }
        }
    }

    fn apply(&mut self, source: &Discovery, page: &mut Page, input: &str) -> Result<()> {
        if input == "l" {
            *page = self.search(source, Query::List)?;
        } else if let Some(text) = input.strip_prefix('/') {
            if !(1..=256).contains(&text.len()) {
                return show("请在 / 后输入 1 到 256 字节。");
            }
            *page = self.search(source, Query::Literal(text))?;
        } else {
            return self.choose(source, page, input);
        }
        page.display()
    }

    fn choose(&mut self, source: &Discovery, page: &mut Page, input: &str) -> Result<()> {
        match input {
            "n" if page.offset + PAGE < page.len() => page.offset += PAGE,
            "p" if page.offset > 0 => page.offset -= PAGE,
            _ => return self.preview(source, page, input),
        }
        page.showing = None;
        self.read(WorkspaceRoots::verify)?;
        page.display()
    }

    fn preview(&mut self, source: &Discovery, page: &mut Page, input: &str) -> Result<()> {
        let (index, start) = match page.selection(input) {
            Ok(position) => position,
            Err(message) => return show(message),
        };
        let lines = self.read(|_| {
            source.read_lines(
                &page.report.files()[index],
                start..=start + ROWS - 1,
                &Cancellation::new(),
            )
        })?;
        page.pin(index, lines.digest())?;
        let file = &page.report.files()[index];
        let total = lines.total_lines();
        view::preview(file.path(), start, lines.text(), total)?;
        page.showing = Some(Section {
            index,
            start,
            total,
        });
        Ok(())
    }
}

fn first_line(file: &Found) -> Option<usize> {
    file.locations().first().map(|hit| hit.line)
}

struct Section {
    index: usize,
    start: usize,
    total: usize,
}

impl Section {
    fn adjacent(&self, forward: bool) -> Result<usize> {
        if self.total == 0 {
            return Err("空文件，没有更多内容。");
        }
        if forward {
            if self.total.saturating_sub(self.start) < ROWS {
                return Err("已到末段。");
            }
            return Ok(self.start + ROWS);
        }
        if self.start == 1 {
            return Err("已到开头。");
        }
        Ok(self.start.saturating_sub(ROWS).max(1))
    }
}

struct Page {
    report: Report,
    offset: usize,
    showing: Option<Section>,
    versions: Vec<Option<[u8; 32]>>,
}

impl Page {
    fn new(report: Report) -> Self {
        Self {
            versions: vec![None; report.files().len()],
            report,
            offset: 0,
            showing: None,
        }
    }

    // The initial listing only knows metadata. Pin the full content
    // independently of the currently displayed page and line range.
    fn pin(&mut self, index: usize, digest: [u8; 32]) -> Result<()> {
        let pinned = self.versions[index].get_or_insert(digest);
        if *pinned != digest {
            return Err(explain(Error::Conflict));
        }
        Ok(())
    }

    fn len(&self) -> usize {
        self.report.files().len()
    }

    fn selection(&self, input: &str) -> Result<(usize, usize)> {
        if matches!(input, "+" | "-") {
            let shown = self.showing.as_ref().ok_or("请先输入本页编号。")?;
            return Ok((shown.index, shown.adjacent(input == "+")?));
        }
        self.pick(input).ok_or("请用本页编号或可用操作。")
    }

    fn pick(&self, input: &str) -> Option<(usize, usize)> {
        let index = input.parse::<usize>().ok()?.checked_sub(1)?;
        if !(self.offset..self.offset + PAGE).contains(&index) {
            return None;
        }
        let file = self.report.files().get(index)?;
        Some((index, first_line(file).unwrap_or(1)))
    }

    fn display(&self) -> Result<()> {
        if self.report.has_omissions() {
            show("部分内容已省略，结果不完整。")?;
        }
        if self.len() == 0 {
            return show("本次未找到候选。可换词或按 l。");
        }
        show(&format!(
            "候选 {} 项 · 第 {}/{} 页",
            self.len(),
            self.offset / PAGE + 1,
            self.len().div_ceil(PAGE)
        ))?;
        for (i, file) in self
            .report
            .files()
            .iter()
            .enumerate()
            .skip(self.offset)
            .take(PAGE)
        {
            let suffix = first_line(file)
                .map(|n| format!(" · 首次命中第 {n} 行"))
                .unwrap_or_default();
            show(&format!(
                "[{}] {}{suffix}",
                i + 1,
                file.path().escape_debug()
            ))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::DirBuilderExt;

    #[test]
    fn matching_metadata_still_requires_the_original_contents() {
        let home = tempfile::tempdir().unwrap();
        for name in ["first.rs", "second.rs"] {
            std::fs::write(home.path().join(name), b"sample").unwrap();
        }
        let source = Discovery::open(home.path(), ".", &["rs"]).unwrap();
        let mut page = Page::new(source.inspect(Query::List, &Cancellation::new()).unwrap());
        // Inject the digest after metadata validation. An actual rewrite
        // typically changes ctime and stops earlier inside Discovery.
        page.pin(0, [1; 32]).unwrap();
        page.pin(1, [2; 32]).unwrap();
        assert_eq!(page.pin(0, [2; 32]), Err(explain(Error::Conflict)));
        page.pin(0, [1; 32]).unwrap();
    }

    #[test]
    fn outstanding_reader_prevents_success_and_reentry() {
        let home = tempfile::tempdir().unwrap();
        let project = home.path().join("repo");
        let private = home.path().join("state");
        for dir in [&project, &private] {
            std::fs::DirBuilder::new().mode(0o700).create(dir).unwrap();
        }
        let mut owner = Registration::open(&project, &private, &[]).unwrap();
        let visit = owner.visit();
        let held = owner
            .with_roots(visit, || true, |r| r.discovery(".", &["rs"]))
            .unwrap();
        let Err(mut pending) = retire(owner, visit) else {
            panic!("a reader still holds the scope");
        };
        assert_eq!(pending.reason, Error::Busy);
        assert!(pending.to_string().contains("关闭未确认"));
        assert_eq!(pending.entry.reopen(visit), Err(Error::Busy));
        assert!(held.inspect(Query::List, &Cancellation::new()).is_err());
        drop(held);
        pending.entry.close(visit).unwrap();
        let uncertain = Unclosed {
            entry: pending.entry,
            reason: Error::Unknown,
        };
        assert!(uncertain.to_string().contains("不要重新进入"));
        assert!(!format!("{uncertain:?}").contains("repo"));
    }
}
