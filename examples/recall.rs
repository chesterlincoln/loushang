//! Local host on temporary, synthetic data. No client supplies a path or Grant.
use loushang::harness::{
    Action, Binding, Entry, SessionDirectory,
    discovery::{self, Access, Grant, Visibility},
    inputs::Request,
};
use loushang::hosting::{StateLease, WorkspaceRoots};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Reader {
    lease: StateLease,
    current: Grant,
    original: String,
}
impl Access for Reader {
    fn current(&self) -> Option<&Grant> {
        Some(&self.current)
    }
    fn confirm(&self, root: &File) -> bool {
        self.lease.confirm(root).is_ok()
    }
    fn stopped(&self) -> bool {
        false
    }
    fn visibility(&self, b: &Binding) -> Visibility {
        if b.session == "monthly" {
            Visibility::Inputs
        } else {
            Visibility::Hidden
        }
    }
    fn include(&self, _: &Binding, e: &Entry, _: Option<&Request>) -> Option<bool> {
        // Verify against the original submission retained by this host.
        match &e.action {
            Action::Begin { prompt } if e.op == "first" && prompt == &self.original => Some(true),
            _ => None,
        }
    }
}

fn prepare(dir: &Path, grant: &Grant, text: &str) -> Result<()> {
    let mut writer = SessionDirectory::scan(dir)?.create(Binding {
        product: grant.product.clone(),
        workspace: grant.project.clone(),
        session: "monthly".into(),
        model: "offline".into(),
    })?;
    writer.rename("title", 0, "月报")?;
    writer.apply(
        "first",
        Action::Begin {
            prompt: text.into(),
        },
    )?;
    Ok(())
}

fn show(reader: &Reader, dir: &Path, out: &mut impl Write) -> Result<()> {
    let listing = discovery::list(dir, &reader.current, reader)?;
    if !listing.gaps().is_empty() {
        writeln!(
            out,
            "{} 扫描不完整，请核实来源后重新选择。",
            reader.current.project
        )?;
        return Ok(());
    }
    // The user has chosen a specific project and id, never just the title.
    let id = "monthly";
    let row = listing
        .rows()
        .iter()
        .find(|r| r.id() == id && r.readable())
        .ok_or("未找到可回看的会话，请核实权限并重新选择")?;
    let view = row.preview(dir, reader, id, None)?;
    let (_, text) = view.inputs().next_back().ok_or("没有可见输入")?;
    writeln!(
        out,
        "{}/{} {:?} 最近输入 {:?}",
        reader.current.project,
        id,
        row.title().unwrap_or("未命名"),
        text
    )?;
    Ok(())
}

fn exercise(
    project: &str,
    generation: u64,
    text: &str,
    broken: bool,
    out: &mut impl Write,
) -> Result<()> {
    let temp = tempfile::tempdir()?;
    let work = temp.path().join("work");
    fs::create_dir(&work)?;
    let dir = temp.path().join("state");
    let roots = WorkspaceRoots::initialize(work, &dir, &[])?;
    let reader = Reader {
        lease: roots.state_dir()?,
        current: Grant {
            product: "notes".into(),
            project: project.into(),
            source: format!("private-{project}"),
            viewer: "owner".into(),
            target: "report".into(),
            generation,
        },
        original: text.into(),
    };
    prepare(&dir, &reader.current, text)?;
    if broken {
        // Only this disposable fixture injects and removes a malformed copy.
        let copy = dir.join("copy.json");
        fs::copy(dir.join("monthly.json"), &copy)?;
        fs::write(&copy, b"{")?;
        show(&reader, &dir, out)?;
        fs::remove_file(copy)?;
    }
    show(&reader, &dir, out)?;
    drop(reader);
    roots.try_release().map_err(|(e, _)| e)?;
    Ok(())
}

fn main() -> Result<()> {
    let mut out = io::stdout().lock();
    exercise("东区", 1, "统计东区收入", true, &mut out)?;
    exercise("西区", 2, "统计西区支出", false, &mut out)?;
    out.flush()?;
    Ok(())
}
