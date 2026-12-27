//! 只在脚本分配的私有目录运行。每个目录模拟独立宿主，固定一项原始意图。
use loushang::apphost::selection::{Error, Host, Origin, Preview, Settings};
use loushang::{
    ai::{CatalogLayers, HttpAdapter, Model, Reasoning, ResolvedReasoning},
    harness::{Binding, HistoryCheckpoint, Session, SessionDirectory},
};
use std::{
    env,
    fs::File,
    io::{self, Read, Write},
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const OP: &str = "send-7";
const TEXT: &str = "复核清单";
const MODEL: &str = "lab:west:writer";
const URL: &str = "https://mock.example.org/v1/chat/completions";
const CATALOG: &str = r#"{"bindings":[{
    "id":"lab:west:writer","displayName":"Writer","baseUrl":"https://mock.example.org/v1",
    "protocol":"openai-completions","capabilities":{
        "contextWindow":8192,"input":["text"],"output":["text"],"stream":true,
        "toolUse":false,"reasoning":false,"structuredOutput":false,
        "attachment":false,"temperature":false}
}]}"#;

// 固定的合成操作，除账号外的接收范围、模型声明、输入和档位均由本程序固定。
// 真实宿主须独立保存完整意图和确认，不能从当前偏好重建。
fn configure(account: &str) -> Result<(Host, Model)> {
    let settings = Settings {
        models: CatalogLayers {
            user: &[CATALOG],
            project: &[],
        }
        .build_with_origins()?,
        user: MODEL.parse()?,
        project: None,
    };
    let model = settings.pick(None)?.0.clone();
    let mut host = Host::new(settings, 16384);
    host.authorize(
        HttpAdapter::api_key(&model, "synthetic")?,
        account,
        URL,
        || true,
    )?;
    Ok((host, model))
}

fn matches_intent(preview: &Preview, model: &Model, account: &str) -> bool {
    let c = preview.choice();
    c.account == account
        && &c.model == model
        && c.url == URL
        && c.version == 1
        && c.origin == Origin::User
        && c.requested == Reasoning::Default
        && c.effective == ResolvedReasoning::ProviderDefault
        && preview.text() == TEXT
}

fn submit(root: &Path, binding: &Binding, account: &str, cancel: bool) -> Result<()> {
    let (mut host, model) = configure(account)?;
    let draft = host.preview(None, Reasoning::Default, TEXT)?;
    let ticket = host.confirm(draft)?;
    if cancel {
        host.cancel();
        if !matches!(
            host.start_first(
                ticket,
                |_| Err(io::ErrorKind::PermissionDenied.into()),
                None
            ),
            Err(Error::Stale)
        ) {
            return Err("旧票未失效".into());
        }
        return Ok(());
    }
    host.start_first(
        ticket,
        |preview| {
            if !matches_intent(preview, &model, account) {
                return Err(io::ErrorKind::InvalidData.into());
            }
            admit(root, binding, account, preview.text())
        },
        None,
    )
    .map_err(|_| PENDING)?;
    // 不交给模型，模拟客户端在取得回执前断线。
    Ok(())
}

fn admit(root: &Path, binding: &Binding, account: &str, text: &str) -> io::Result<()> {
    permit()?;
    let directory = SessionDirectory::scan(root).map_err(io::Error::other)?;
    ensure_unused(root)?;
    save("intent", account.as_bytes())?;
    permit()?;
    let writer = directory
        .create_first(binding, OP, text)
        .map_err(io::Error::other)?;
    save_receipt(root, writer.session(), account)
}

fn ensure_unused(root: &Path) -> io::Result<()> {
    // 独占的单操作槽。原意图缺失且仍有占用时禁止补建。
    if root.read_dir()?.next().is_some() || occupied("receipt")? || occupied("receipt.record")? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    Ok(())
}

// 只把明确不存在视为空位。链接和无法核实的记录均不用于回读。
fn occupied(name: &str) -> io::Result<bool> {
    match std::fs::symlink_metadata(name) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
        Ok(meta) if meta.is_symlink() => Err(io::ErrorKind::InvalidData.into()),
        Ok(_) => Ok(true),
    }
}

fn save_receipt(root: &Path, writer: &Session, account: &str) -> io::Result<()> {
    permit()?;
    let view = Session::inspect(root, writer.binding())
        .map_err(io::Error::other)?
        .ok_or(io::ErrorKind::NotFound)?;
    if view.since(0).map_err(io::Error::other)? != writer.since(0).map_err(io::Error::other)? {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let progress = view.history_checkpoint(1).map_err(io::Error::other)?;
    confirm(&serde_json::to_vec(&(account, progress))?)
}

// 本例的单操作槽只用一次。先同步原件与目录，再发布不覆盖的查询入口。
// 入口消失时宁可待核，不从仍可见的暂存文件恢复。
fn confirm(bytes: &[u8]) -> io::Result<()> {
    save("receipt.record", bytes)?;
    permit()?;
    std::fs::hard_link("receipt.record", "receipt")
}

fn save(name: &str, bytes: &[u8]) -> io::Result<()> {
    permit()?;
    let mut file = File::create_new(name)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    File::open(".")?.sync_all()
}

fn read(name: &str) -> io::Result<Vec<u8>> {
    if !occupied(name)? {
        return Err(io::ErrorKind::NotFound.into());
    }
    let mut bytes = Vec::new();
    File::open(name)?.take(1025).read_to_end(&mut bytes)?;
    if bytes.len() > 1024 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}

fn receipt(account: &str) -> Result<HistoryCheckpoint> {
    let (owner, known): (String, HistoryCheckpoint) = serde_json::from_slice(&read("receipt")?)?;
    if owner != account {
        return Err("回执与原意图不符".into());
    }
    Ok(known)
}

fn check(root: &Path, binding: &Binding, account: &str) -> Result<u64> {
    let known = receipt(account)?;
    verify()?;
    let source = SessionDirectory::scan(root)?;
    let item = source.summary(&binding.session)?;
    let selection = source.prepare_resume(&item)?;
    let view = selection.snapshot();
    let sequence = view.first_sequence(binding, OP, TEXT)?;
    view.since_checkpoint(&known)?;
    if known.revision() != sequence {
        return Err("首条进度不符".into());
    }
    Ok(sequence)
}

// 私有夹具内只有一个主体。读权由宿主独立控制，不从模型账号推断。
fn verify() -> Result<()> {
    match read("reader").as_deref() {
        Ok(b"allowed") => Ok(()),
        _ => Err("无权访问".into()),
    }
}

// 内部 I/O 只保留错误类别，交付前统一决定是否允许披露。
fn permit() -> io::Result<()> {
    verify().map_err(|_| io::ErrorKind::PermissionDenied.into())
}

fn account(bytes: &[u8]) -> Result<&'static str> {
    match bytes {
        b"Blue" => Ok("Blue"),
        b"Gold" => Ok("Gold"),
        _ => Err("未知账号".into()),
    }
}

const PENDING: &str = "受理待核实，请保留原操作号，勿重发";

// 只有回读需要向终端展示原账号与受理序号。
type Reply = Option<(&'static str, u64)>;

fn lookup(root: &Path, binding: &Binding, proposed: Option<&str>) -> Result<Reply> {
    verify()?;
    let original = read("intent").map_err(|_| PENDING)?;
    verify()?;
    let owner = account(&original).map_err(|_| PENDING)?;
    if proposed.is_some_and(|candidate| candidate != owner) {
        return Err("同号参数冲突".into());
    }
    let sequence = check(root, binding, owner).map_err(|_| PENDING)?;
    Ok(Some((owner, sequence)))
}

fn request() -> Result<(String, Option<String>)> {
    // 非 UTF-8 参数也作为无效选择拒绝，保留其位置。
    let mut args = env::args_os()
        .skip(1)
        .map(|arg| arg.into_string().unwrap_or_default());
    let mode = args.next().ok_or("缺操作")?;
    if args.next().as_deref() != Some(OP) {
        return Err("操作号不符".into());
    }
    let choice = args.next();
    if args.next().is_some() {
        return Err("参数过多".into());
    }
    Ok((mode, choice))
}

fn selected_account(choice: Option<String>) -> Result<&'static str> {
    match choice {
        Some(name) => account(name.as_bytes()),
        None => account(&read("default")?),
    }
}

fn send(root: &Path, binding: &Binding, choice: Option<String>, cancel: bool) -> Result<Reply> {
    let selected = selected_account(choice)?;
    // 默认配置读取可能阻塞。判定意图是否存在之前重新核权。
    verify()?;
    if !cancel && occupied("intent").map_err(|_| PENDING)? {
        return lookup(root, binding, Some(selected));
    }
    submit(root, binding, selected, cancel)?;
    Ok(None)
}

fn dispatch() -> Result<Reply> {
    let root = env::current_dir()?.join("sessions");
    let binding = Binding {
        session: "session-7".into(),
        product: "review".into(),
        workspace: "project-1".into(),
        model: MODEL.into(),
    };
    let (mode, choice) = request()?;
    match mode.as_str() {
        "query" if choice.is_none() => lookup(&root, &binding, None),
        "cancel" | "submit" => send(&root, &binding, choice, mode == "cancel"),
        _ => Err("请用 query 和原操作号查询".into()),
    }
}

fn main() -> Result<()> {
    verify()?;
    // 受信宿主只计算结果。所有成功、失败和取消都在同一交付点复核。
    let result = dispatch();
    verify()?;
    if let Some((account, sequence)) = result? {
        let mut out = io::stdout().lock();
        writeln!(out, "{OP} 已受理，账号 {account}，第 {sequence} 条")?;
        writeln!(out, "未调用模型。无需重新发送。")?;
        out.flush()?;
    }
    Ok(())
}
