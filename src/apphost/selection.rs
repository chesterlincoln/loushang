//! 受信宿主内的首条文本选择。单个实例仅服务一个工作区、一个会话、一个写者。
//! 不持久化、不发送。受理回执和操作号核验由宿主唯一的受理端负责。
mod authorization;

use self::authorization::Grant;
use crate::ai::{
    CallError, HttpAdapter, LayeredCatalog, Model, ModelId, Reasoning, ResolvedReasoning,
};
use std::{io, sync::Arc};

/// 产品提供已审核的目录快照及完整默认身份。
pub struct Settings {
    pub models: LayeredCatalog,
    pub user: ModelId,
    pub project: Option<ModelId>,
}

/// 选择来源。模型声明本身另见 Model::source。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    User,
    Project,
    Draft,
}

#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    Missing,
    Stale,
    Started,
    Request(CallError),
    /// 必需的受理未返回成功。不能推断是否已写入。
    Admission(io::ErrorKind),
    /// 先按原操作号核实结果。此实例不重复调用受理端。
    CheckAdmission,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing => f.write_str("模型已不在目录，请重新选择"),
            Self::Stale => f.write_str("确认已失效，请重新预览"),
            Self::Started => f.write_str("此流程已首发，本次未提交。请查首条请求"),
            Self::Request(error) => write!(f, "请求未通过检查（{error}）"),
            Self::Admission(_) | Self::CheckAdmission => {
                f.write_str("请按原操作号核实受理结果，勿重复提交")
            }
        }
    }
}
impl std::error::Error for Error {}

impl From<CallError> for Error {
    fn from(error: CallError) -> Self {
        Self::Request(error)
    }
}

impl Settings {
    /// 只有缺省时才取下一层。找不到明确指定的完整身份时停止。
    pub fn pick(&self, draft: Option<&ModelId>) -> Result<(&Model, Origin), Error> {
        let (id, origin) = match (draft, &self.project) {
            (Some(id), _) => (id, Origin::Draft),
            (None, Some(id)) => (id, Origin::Project),
            (None, None) => (&self.user, Origin::User),
        };
        let model = self.models.catalog().get(id).map_err(|_| Error::Missing)?;
        Ok((model, origin))
    }
}

/// 仅供受信宿主查阅。版本只用于显示，不能证明授权或受理。
pub struct Choice {
    pub version: u64,
    pub model: Model,
    pub origin: Origin,
    pub account: String,
    pub url: String,
    pub requested: Reasoning,
    pub effective: ResolvedReasoning,
}

/// 绑定一次确认的完整输入，不能替换其中的选择或正文。
pub struct Preview {
    identity: Arc<()>,
    choice: Arc<Choice>,
    text: String,
}

impl Preview {
    pub fn choice(&self) -> &Choice {
        &self.choice
    }
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// 按值交还原宿主。丢弃即放弃本次提交。
pub struct Ticket(Preview);

/// 只在受理端明确成功之后返回。
#[derive(Debug, PartialEq, Eq)]
pub enum Preference {
    NotRequested,
    Saved,
    Failed(io::ErrorKind),
}

type SavePreference<'a> = &'a mut dyn FnMut(&ModelId) -> io::Result<()>;

impl Preference {
    fn after_admission(id: &ModelId, save: Option<SavePreference<'_>>) -> Self {
        let Some(write) = save else {
            return Self::NotRequested;
        };
        match write(id) {
            Ok(()) => Self::Saved,
            Err(e) => Self::Failed(e.kind()),
        }
    }
}

// 只防止重复进入本地回调，不代替受理端日志。
enum First {
    Ready,
    Check,
    Started,
}

pub struct Host {
    settings: Settings,
    max_bytes: usize,
    grant: Option<Grant>,
    version: u64,
    identity: Arc<()>,
    current: Option<Arc<Choice>>,
    first: First,
}

impl Host {
    /// 产品限制单条正文 UTF-8 字节数。SDK 仍单独核对原始输入与编码后大小。
    pub fn new(settings: Settings, max_bytes: usize) -> Self {
        Self {
            settings,
            max_bytes,
            grant: None,
            version: 0,
            identity: Arc::new(()),
            current: None,
            first: First::Ready,
        }
    }

    /// 加载前先 revoke。只安装校验成功的整批设置，旧许可不会恢复。
    pub fn replace(&mut self, settings: Settings) {
        self.revoke();
        self.settings = settings;
    }

    /// 安装已独立核实模型、账号和归属的 HTTP 凭证及获准的完整规范化地址。
    /// active 只查该代授权，须同步、有界、可重复，失效后不得恢复为真。
    pub fn authorize(
        &mut self,
        http: HttpAdapter,
        account: &str,
        url: &str,
        active: impl Fn() -> bool + Send + Sync + 'static,
    ) -> Result<(), Error> {
        self.revoke();
        self.grant = Some(Grant::new(http, account, url, active)?);
        Ok(())
    }

    pub fn revoke(&mut self) {
        self.cancel();
        self.grant = None;
    }

    /// 作废待确认和排队许可，不会收回已经受理的请求。
    pub fn cancel(&mut self) {
        self.identity = Arc::new(());
    }

    /// 最后确认的选择。受理成功前不能将其作为会话绑定发布。
    pub fn current(&self) -> Option<&Choice> {
        self.current.as_deref()
    }

    /// 每次编辑都作废旧请求，失败时也不恢复旧票。
    pub fn preview(
        &mut self,
        draft: Option<&ModelId>,
        requested: Reasoning,
        text: &str,
    ) -> Result<Preview, Error> {
        self.cancel();
        if text.len() > self.max_bytes {
            return Err(CallError::Limit.into());
        }
        if text.trim().is_empty() {
            return Err(CallError::InvalidInput.into());
        }
        let (model, origin) = self.settings.pick(draft)?;
        let grant = self.grant.as_ref().ok_or(CallError::Authentication)?;
        let effective = grant.prepare(model, &requested, text)?;
        self.version = self.version.checked_add(1).ok_or(CallError::Limit)?;
        let choice = Choice {
            version: self.version,
            model: model.clone(),
            origin,
            account: grant.account.clone(),
            url: grant.url.clone(),
            requested,
            effective,
        };
        Ok(Preview {
            identity: self.identity.clone(),
            choice: Arc::new(choice),
            text: text.into(),
        })
    }

    fn check(&self, preview: &Preview) -> Result<&Grant, Error> {
        if !Arc::ptr_eq(&self.identity, &preview.identity) {
            return Err(Error::Stale);
        }
        self.grant
            .as_ref()
            .filter(|g| g.active())
            .ok_or(Error::Stale)
    }

    pub fn reject(&mut self, preview: Preview) -> Result<(), Error> {
        self.check(&preview)?;
        self.cancel();
        Ok(())
    }

    /// 本地确认。此时不受理、不保存偏好。
    pub fn confirm(&mut self, preview: Preview) -> Result<Ticket, Error> {
        self.check(&preview)?;
        self.current = Some(preview.choice.clone());
        Ok(Ticket(preview))
    }

    /// 仅把输入交给原操作的唯一受理端。admit 须在持久提交已知成功后才返回 Ok。
    /// 结果不明时返回错误，另向该端按操作号查询。受理端不得在提交前外发。
    /// 只有用户明确要求保存时才提供 save。回调均须同步、有界。
    pub fn start_first(
        &mut self,
        ticket: Ticket,
        admit: impl FnOnce(&Preview) -> io::Result<()>,
        save: Option<SavePreference<'_>>,
    ) -> Result<Preference, Error> {
        let Ticket(p) = ticket;
        let grant = self.check(&p)?;
        match self.first {
            First::Started => return Err(Error::Started),
            First::Check => return Err(Error::CheckAdmission),
            First::Ready => {}
        }
        let c = p.choice();
        grant.prepare(&c.model, &c.requested, p.text())?;
        self.first = First::Check;
        admit(&p).map_err(|e| Error::Admission(e.kind()))?;
        self.first = First::Started;
        Ok(Preference::after_admission(c.model.id(), save))
    }
}
