//! 受信本机启动器保管登记、授权和原报告。一次只服务一个前台终端。
use crate::view::{self, Result, show};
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

const PAGE: usize = 8;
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

pub fn run(root: &Path, tree: &str, ext: &[String]) -> Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("请在本机交互终端打开，不支持重定向。");
    }
    let mut entry = register(root)?;
    loop {
        let visit = entry.visit();
        let outcome = enter(&mut entry, visit, tree, ext);
        entry
            .close(visit)
            .map_err(|_| "关闭未确认，请核实原登记。")?;
        if !outcome? {
            return show("已关闭。未删除历史。");
        }
        entry.reopen(visit).map_err(explain)?;
    }
}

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
        Ok(Page { report, offset: 0 })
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
            _ => {
                let Some(file) = page.pick(input) else {
                    return show("请用本页编号或可用操作。");
                };
                let start = first_line(file).unwrap_or(1);
                let lines = self
                    .read(|_| source.read_lines(file, start..=start + 5, &Cancellation::new()))?;
                return view::preview(file.path(), start, lines.text(), lines.total_lines());
            }
        }
        self.read(WorkspaceRoots::verify)?;
        page.display()
    }
}

fn first_line(file: &Found) -> Option<usize> {
    file.locations().first().map(|hit| hit.line)
}

struct Page {
    report: Report,
    offset: usize,
}

impl Page {
    fn len(&self) -> usize {
        self.report.files().len()
    }

    fn pick(&self, input: &str) -> Option<&Found> {
        let index = input.parse::<usize>().ok()?.checked_sub(1)?;
        if !(self.offset..self.offset + PAGE).contains(&index) {
            return None;
        }
        self.report.files().get(index)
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
            show(&format!("[{}] {}{suffix}", i + 1, file.path()))?;
        }
        Ok(())
    }
}
