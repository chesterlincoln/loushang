//! 同一受信宿主保管确认信息。原写者退出后，新进程只读核对。
//! 原库与权限是固定的合成样本。没有真实派发或执行权接管。
use loushang::harnesswork::{
    attempts::*,
    lifecycle::{self, Action, Certificate, Command, Decision, Outcome, Phase, Supervisor},
    rebuild::*,
    *,
};
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
    process::{Command as Process, Stdio},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn contract() -> Admission {
    Admission {
        operation: "enroll".into(),
        work: WorkId {
            scope: Scope {
                product: "inventory".into(),
                workspace: "west".into(),
            },
            id: "w7".into(),
        },
        target: "cycle-count".into(),
        revision: 2,
        batch: "march".into(),
        method: "quantity-check".into(),
        method_revision: 3,
        binding: "stock-v3".into(),
        steps: ["count", "verify"]
            .map(|s| Step {
                id: s.into(),
                role: s.into(),
            })
            .to_vec(),
        origins: vec![Origin {
            store: "log".into(),
            session: "warehouse".into(),
            branch: "main".into(),
        }],
    }
}
fn source() -> Source {
    Source {
        work: contract().work,
        origin: contract().origins[0].clone(),
        position: 1,
        version: "row-1".into(),
    }
}
fn create(path: impl AsRef<Path>, bytes: &[u8]) -> Result<()> {
    let mut file = fs::File::create_new(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

// 即使样本很小也在读入时限制分配，超量直接拒绝，不接受可读前缀。
const FRAME: usize = 32 * 1024 * 1024;
const MARK: usize = 512;
const ROW: usize = 64;
fn limited(reader: impl Read, max: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(max as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > max {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "超过读取上限"));
    }
    Ok(bytes)
}
fn load(path: impl AsRef<Path>, max: usize) -> io::Result<Vec<u8>> {
    limited(fs::File::open(path)?, max)
}

// 读原库，按冻结的数量规则核实当时输入错误。不得用待验工作帧生成这份原证。
fn invalid_row() -> std::result::Result<(), Issue> {
    let row = load("stock.csv", ROW).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => Issue::Missing,
        io::ErrorKind::InvalidData => Issue::Corrupt,
        io::ErrorKind::PermissionDenied => Issue::Denied,
        _ => Issue::Unconfirmed,
    })?;
    if row == b"beans,-3\n" {
        Ok(())
    } else {
        Err(Issue::Corrupt)
    }
}

struct Live {
    attempt: std::cell::OnceCell<Receipt>,
}
impl Reader for Live {
    fn read(&self, s: &Source) -> std::result::Result<Proof, Issue> {
        if s != &source() {
            return Err(Issue::Missing);
        }
        invalid_row()?;
        Ok(Proof {
            source: source(),
            attempt: self.attempt.get().ok_or(Issue::Unconfirmed)?.clone(),
            actor: "operator".into(),
            effect: "count-7".into(),
            subject: None,
            finding: Finding::Failed(Failure::Input),
        })
    }
    fn current(&self, _: &WorkId) -> std::result::Result<Artifact, Issue> {
        Err(Issue::Missing)
    }
}
impl Supervisor for Live {
    fn certify(&self, head: &Receipt, c: &Command) -> std::result::Result<Certificate, Issue> {
        let decision = match c.action {
            Action::Start | Action::Dispatch(_) => Decision::Ready,
            Action::Close => Decision::Settled,
            _ => return Err(Issue::Unsupported),
        };
        Ok(Certificate {
            head: head.clone(),
            command: c.clone(),
            id: "fixture-check".into(),
            decision,
        })
    }
}

fn change(
    book: &mut Ledger,
    src: &Evidence<Live>,
    h: &Receipt,
    op: &str,
    action: Action,
) -> Result<Receipt> {
    let c = Command {
        operation: op.into(),
        actor: "lead".into(),
        action,
    };
    let lifecycle::Change::Applied(r) = book.control(h, c, src)? else {
        return Err("没有新确认".into());
    };
    Ok(r)
}
fn write_history(failed: bool) -> Result<()> {
    let a = contract();
    let mut book = Ledger::new(a.work.scope.clone())?;
    create("original-id", &book.archive_id())?;
    let src = Evidence::new(Live {
        attempt: Default::default(),
    });
    let h = book.accept(a)?;
    let h = change(&mut book, &src, &h, "start", Action::Start)?;
    let intent = book.attempt(
        &h,
        Attempt {
            operation: "prepare".into(),
            step: "count".into(),
            actor: "operator".into(),
            effect: "count-7".into(),
            subject: None,
        },
        &src,
    )?;
    src.reader()
        .attempt
        .set(intent.clone())
        .map_err(|_| "意图重复")?;
    let dispatch = change(
        &mut book,
        &src,
        &intent,
        "handoff",
        Action::Dispatch(intent.clone()),
    )?;
    // 只演示已有结果与工作事实的关联，不实际启动外部操作。
    let head = if failed {
        create("stock.csv", b"beans,-3\n")?;
        let link = book.link(
            &dispatch,
            Link {
                operation: "row".into(),
                step: "count".into(),
                source: source(),
            },
        )?;
        let h = book.report(
            &link,
            Report {
                operation: "error".into(),
                attempt: intent,
                link: link.clone(),
            },
            &src,
        )?;
        change(&mut book, &src, &h, "end", Action::Close)?
    } else {
        dispatch
    };
    let Frame { mark, bytes } = book.capture(&head)?;
    create("facts", &bytes)?;
    // 工作身份由产品的固定合同提供。其他确认信息经独立的管道交还宿主。
    serde_json::to_writer(io::stdout(), &(mark.ledger, mark.sequence, mark.digest))?;
    Ok(())
}

struct OriginalStore {
    ledger: [u8; 16],
}
impl OriginalStore {
    fn value<T>(&self, value: T) -> Original<T> {
        Original {
            ledger: self.ledger,
            work: contract().work,
            value,
        }
    }
}
impl ArchiveReader for OriginalStore {
    fn admission(&self, _: &WorkId) -> std::result::Result<Original<Admission>, Issue> {
        Ok(self.value(contract()))
    }
    fn read(&self, s: &Source) -> std::result::Result<Original<Observation>, Issue> {
        if s != &source() {
            return Err(Issue::Missing);
        }
        invalid_row()?;
        // 此固定原库只保留同一次受理、序号 2 的生产意图和一条数量异常。
        Ok(self.value(Observation {
            source: source(),
            attempt: 2,
            actor: "operator".into(),
            effect: "count-7".into(),
            subject: None,
            result: ObservationResult::Failed(Failure::Input),
        }))
    }
    fn current(&self, _: &WorkId) -> std::result::Result<Original<Artifact>, Issue> {
        Err(Issue::Missing)
    }
}
fn reopen() -> Result<()> {
    let (ledger, sequence, digest) = serde_json::from_slice(&limited(io::stdin(), MARK)?)?;
    let mark = Mark {
        ledger,
        sequence,
        digest,
        work: contract().work,
    };
    let b = Readback::open(&mark, &load("facts", FRAME)?)?;
    let v = b.view()?;
    let original = OriginalStore {
        ledger: load("original-id", 16)?
            .try_into()
            .map_err(|_| "原库身份缺失")?,
    };
    match (&v.lifecycle().phase, v.progress(), b.audit(&original)) {
        (Phase::Running, Progress::Pending(r), Ok(s))
            if v.lifecycle().dispatched.as_ref() == Some(r) && s.reports == 0 =>
        {
            println!(
                "截至 {sequence} 已登记派发，已核对受理，报告 0 份。执行者接收及结果待核实，不重发。"
            )
        }
        (
            Phase::Terminal(Outcome::Failed),
            Progress::Observed(_, Finding::Failed(Failure::Input)),
            Ok(s),
        ) if s.reports == 1 => {
            println!("截至 {sequence} 原工作失败，已核对负库存输入。")
        }
        (Phase::Terminal(Outcome::Failed), _, Err(Fault::Evidence(Issue::Missing))) => {
            println!("截至 {sequence} 仍登记为失败，原库缺行，今天无法核实。")
        }
        _ => return Err("状态或原库与任务不符，停止处理".into()),
    }
    Ok(())
}

fn snapshot(root: &Path) -> Result<std::collections::BTreeMap<std::ffi::OsString, Vec<u8>>> {
    fs::read_dir(root)?
        .map(|entry| {
            let e = entry?;
            let cap = match e.file_name().to_str() {
                Some("facts") => FRAME,
                Some("mark") => MARK,
                Some("original-id") => 16,
                Some("stock.csv" | "offline.csv") => ROW,
                _ => return Err("未知样本文件".into()),
            };
            Ok((e.file_name(), load(e.path(), cap)?))
        })
        .collect()
}
fn demonstrate(failed: bool) -> Result<()> {
    let root = tempfile::tempdir()?;
    let binary = std::env::current_exe()?;
    let mut writer = Process::new(&binary)
        .arg(if failed { "failed" } else { "interrupted" })
        .current_dir(root.path())
        .stdout(Stdio::piped())
        .spawn()?;
    let received = limited(writer.stdout.take().ok_or("缺失回执")?, MARK);
    if !writer.wait()?.success() {
        return Err("原写者未确认，保留待核实责任".into());
    }
    // 宿主独立确认原操作和指定工作，用另一私有目录保管确认信息。
    // 此处只有一个写者，独立目录不防同用户的恶意篡改，不模拟断电。
    let received = received?;
    let (ledger, sequence, digest) = serde_json::from_slice(&received)?;
    let mark = Mark {
        ledger,
        work: contract().work,
        sequence,
        digest,
    };
    let sealed = Readback::open(&mark, &load(root.path().join("facts"), FRAME)?)?;
    if load(root.path().join("original-id"), 16)? != ledger
        || sealed.find("enroll").is_none()
        || sealed.view()?.admission() != &contract()
    {
        return Err("来源或工作不符".into());
    }
    fs::File::open(root.path())?.sync_all()?;
    let trusted = tempfile::tempdir()?;
    let anchor = trusted.path().join("mark");
    create(&anchor, &received)?;
    fs::File::open(trusted.path())?.sync_all()?;
    drop(sealed);
    drop(received);
    for missing in [false, true] {
        if missing {
            if !failed {
                break;
            }
            fs::rename(
                root.path().join("stock.csv"),
                root.path().join("offline.csv"),
            )?;
        }
        let before = snapshot(root.path())?;
        let saved = snapshot(trusted.path())?;
        let confirmed = load(&anchor, MARK)?;
        let mut observer = Process::new(&binary)
            .arg("read")
            .current_dir(root.path())
            .stdin(Stdio::piped())
            .spawn()?;
        let sent = observer
            .stdin
            .take()
            .ok_or("缺少确认通道")?
            .write_all(&confirmed);
        let status = observer.wait()?;
        sent?;
        if !status.success()
            || before != snapshot(root.path())?
            || saved != snapshot(trusted.path())?
        {
            return Err("只读核对失败".into());
        }
    }
    Ok(())
}
fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("interrupted") => write_history(false),
        Some("failed") => write_history(true),
        Some("read") => reopen(),
        None => {
            demonstrate(false)?;
            demonstrate(true)
        }
        _ => Err("不支持的模式".into()),
    }
}

#[test]
fn bounded_reads_reject_even_one_extra_byte() {
    for n in [ROW, MARK, 16] {
        assert_eq!(limited(&vec![0; n][..], n).unwrap().len(), n);
        assert_eq!(
            limited(&vec![0; n + 1][..], n).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }
}
