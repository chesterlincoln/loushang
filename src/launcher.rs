mod browse;

use clap::{Parser, ValueEnum};
use loushang::{
    ai::{Authentication, CallOptions, Catalog},
    apphost::App,
    clients::safe,
    harness::{Binding, Session, governance::Turn, plugins::Registry},
    hosting::{Command, Grant, Workspace},
    production::coding::Coding,
};
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    time::Duration,
};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[derive(ValueEnum, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// 在本机查找项目文件，无需模型和检查命令
    Browse,
    Models,
    Sample,
    Cli,
    Tui,
    Web,
    Gui,
}
#[derive(Parser)]
#[command(
    version,
    about = "Loushang · 在本机查找文件，或逐次批准模型提出的修改和验证",
    after_help = "本机只读  loushang browse --root . --tree src --ext rs\n  受信启动环境须用 LOUSHANG_PRIVATE_ROOTS 列齐现有私有目录（绝对路径，冒号分隔）。\n示例  loushang sample --root /tmp/my-repair\n      loushang cli --root /tmp/my-repair --exercise\n真实模型  loushang cli --model 完整标识 --edit addition.py --read test_addition.py --check /usr/bin/python3 -B test_addition.py"
)]
pub struct Args {
    #[arg(value_enum)]
    pub mode: Mode,
    /// 工作区目录。sample 模式要求它尚不存在
    #[arg(long, default_value = ".")]
    pub root: PathBuf,
    /// browse 查找范围，相对项目根的目录，点表示整个项目
    #[arg(long, conflicts_with_all=["model","exercise","read","edit","session","state","history","plugin","enable","check"])]
    tree: Option<String>,
    /// browse 文件后缀，不带点，可重复
    #[arg(long)]
    ext: Vec<String>,
    /// 模型选择器。用 models 列出
    #[arg(long)]
    model: Option<String>,
    /// 用本地练习响应完成合成任务，不联网
    #[arg(long,conflicts_with_all=["model","edit","read","check"])]
    exercise: bool,
    /// 授权模型读取的 UTF-8 文件，可重复
    #[arg(long)]
    read: Vec<String>,
    /// 授权模型读取、提议替换的文件，可重复
    #[arg(long)]
    edit: Vec<String>,
    /// 会话名称，不含斜杠
    #[arg(long)]
    session: Option<String>,
    /// 独立的私有状态目录
    #[arg(long)]
    state: Option<PathBuf>,
    /// 允许重发最近四轮成功问答，助手每条取前 4096 字符。练习模式不支持摘录
    #[arg(long)]
    history: bool,
    /// 选取本地只读工具声明
    #[arg(long)]
    plugin: Option<PathBuf>,
    /// 仅为该摘要版本授予 read
    #[arg(long, requires = "plugin")]
    enable: Option<String>,
    /// 固定验收命令，之后的所有参数都交给该命令。程序限 /usr/bin
    #[arg(long,num_args=1..,allow_hyphen_values=true)]
    check: Vec<String>,
}
impl Args {
    pub fn validate_mode(&self) -> Result<()> {
        if self.mode == Mode::Browse {
            if self.tree.is_none() || self.ext.is_empty() {
                return Err("请指定查找范围，例如 browse --tree src --ext rs。".into());
            }
        } else if self.tree.is_some() || !self.ext.is_empty() {
            return Err("--tree 和 --ext 只用于 browse。".into());
        }
        Ok(())
    }

    pub fn browse(&self) -> Result<()> {
        let tree = self.tree.as_deref().ok_or("请指定 --tree。")?;
        browse::run(&self.root, tree, &self.ext)
    }
}

pub struct Info {
    pub session: String,
    pub model: String,
    pub root: String,
    pub files: Vec<String>,
    pub command: String,
    pub plugin: String,
    pub privacy: String,
}
impl Info {
    pub fn summary(&self) -> String {
        safe(&format!(
            "Loushang · Coding   {}\n模型  {}\n目录  {}\n文件  {}\n验证  {}\n扩展  {}\n{}",
            self.session,
            self.model,
            self.root,
            self.files.join("  "),
            self.command,
            self.plugin,
            self.privacy
        ))
    }
}

pub fn models() -> Result<()> {
    for m in Catalog::builtin()?.models() {
        println!(
            "{}  {}  {}  {}  {}",
            m.id(),
            m.protocol(),
            m.base_url(),
            if m.capabilities().tool_use {
                "工具"
            } else {
                "对话"
            },
            m.display_name()
        )
    }
    Ok(())
}
fn private_dir(state: Option<&Path>) -> Result<PathBuf> {
    let dir = match state {
        Some(s) => s.to_path_buf(),
        None => std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))
            .ok_or("请用 --state 指定私有状态目录")?
            .join("loushang/sessions"),
    };
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    Ok(dir)
}
pub fn open(a: &Args) -> Result<(App, Info)> {
    let (read, edit, argv, selector) = if a.exercise {
        (
            vec!["test_addition.py".into()],
            vec!["addition.py".into()],
            vec![
                "/usr/bin/python3".into(),
                "-B".into(),
                "test_addition.py".into(),
            ],
            "deepseek:deepseek-v4-pro",
        )
    } else {
        if a.check.is_empty() || a.read.is_empty() && a.edit.is_empty() {
            return Err(
                "请选择 --read 或 --edit 文件，并在最后指定 --check 命令。练习模式用 --exercise"
                    .into(),
            );
        }
        (
            a.read.clone(),
            a.edit.clone(),
            a.check.clone(),
            a.model
                .as_deref()
                .ok_or("请用 --model 选择模型，或运行 loushang models")?,
        )
    };
    let model = Catalog::builtin()?.resolve(selector)?.clone();
    if !model.capabilities().tool_use {
        return Err("此模型仅支持对话，请选择支持工具的模型".into());
    }
    let mut key_hint = String::new();
    if !a.exercise {
        match model.authentication() {
            Authentication::ApiKey { variables, .. } => {
                if !variables
                    .iter()
                    .any(|name| std::env::var(name).is_ok_and(|v| !v.trim().is_empty()))
                {
                    key_hint = format!(" · 未配置 {}，请配置后重启", variables.join(" / "));
                }
            }
            _ => return Err("此模型需要应用外部凭证，请通过 AI SDK 注入令牌".into()),
        }
    }
    let grants = read
        .iter()
        .map(|path| Grant {
            path: path.clone(),
            writable: false,
        })
        .chain(edit.iter().map(|path| Grant {
            path: path.clone(),
            writable: true,
        }))
        .collect();
    let workspace = Workspace::open(
        &a.root,
        grants,
        Command {
            argv: argv.clone(),
            timeout: Duration::from_secs(15),
        },
    )?;
    let mut registry = Registry::new(&["read", "write", "verify"])?;
    let plugin = if let Some(path) = &a.plugin {
        let rev = registry.install_file(path)?;
        let names = registry
            .inspect(&rev)?
            .iter()
            .map(|c| format!("{} → {}", c.name, c.operation))
            .collect::<Vec<_>>()
            .join(", ");
        let state = match &a.enable {
            Some(hash) if *hash == rev.digest => {
                registry.enable(&rev, &["read"])?;
                "已启用"
            }
            Some(_) => return Err("扩展内容已变，请检查新摘要后重新授权".into()),
            None => "未启用 · 用 --enable 指定摘要后重新启动",
        };
        format!(
            "{} · {} · {} · {} · {}",
            path.display(),
            rev.id,
            names,
            rev.digest,
            state
        )
    } else {
        "未选取".into()
    };
    let product = if a.exercise {
        "coding.exercise.v1"
    } else {
        "coding.repair.v1"
    };
    let session = a.session.clone().unwrap_or_else(|| {
        let hash = Sha256::digest(format!("{product}|{}|{}", workspace.identity(), model.id()));
        format!("work-{}", &format!("{hash:x}")[..16])
    });
    let state = private_dir(a.state.as_deref())?;
    let log = Session::open(
        state,
        Binding {
            session: session.clone(),
            model: model.id().to_string(),
            workspace: workspace.identity().into(),
            product: product.into(),
        },
    )?;
    let files = workspace
        .files()
        .map(|name| {
            format!(
                "{} {}",
                if workspace.writable(name) {
                    "可提议修改"
                } else {
                    "只读"
                },
                name
            )
        })
        .collect();
    let info = Info {
        session,
        model: if a.exercise {
            "本地练习 · 离线".into()
        } else {
            format!("{} · {}{}", model.id(), model.base_url(), key_hint)
        },
        root: a.root.canonicalize()?.display().to_string(),
        files,
        command: format!("{argv:?}"),
        plugin,
        privacy: if a.exercise {
            "仅处理合成练习。输入“修复加法”开始，输入“慢响应”测试取消。".into()
        } else {
            format!(
                "发送即授权向所选模型提交任务、授权文件及工具输出。{}",
                if a.history {
                    "会重发最近四轮成功问答，助手每条取前 4096 字符，非完整会话。"
                } else {
                    "不重发历史问答。"
                }
            )
        },
    };
    let mut turn = Turn::new(model);
    turn.include_history = a.history;
    if a.exercise {
        turn.options = CallOptions::with_adapter(super::exercise::Local);
    }
    Ok((
        App::open(log, Coding::new(workspace, registry), turn)?,
        info,
    ))
}
