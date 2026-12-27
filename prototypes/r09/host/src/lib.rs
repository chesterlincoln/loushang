//! 可信单写者的内存原型。只调用 SDK 的离线准备，发送终点是调用者的内存收件器。
#![forbid(unsafe_code)]
use loushang::ai::{
    Adapter, CallError, Context, Generation, HttpAdapter, LayeredCatalog, Model, ModelId,
    Reasoning, Request, ResolvedReasoning,
};
use serde_json::Value;
use std::{io, sync::Arc};

pub struct Settings {
    pub models: LayeredCatalog,
    pub user: ModelId,
    pub project: Option<ModelId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    User,
    Project,
    Draft,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Missing,
    Stale,
    Started,
    Request(CallError),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing => f.write_str("模型已不在目录，请重新选择"),
            Self::Stale => f.write_str("确认已失效，请重新预览"),
            Self::Started => f.write_str("此流程已首发，本次未提交。请查首条请求"),
            Self::Request(error) => write!(f, "请求未通过检查（{error}）"),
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

/// 由受信装配方独立提供，只有虚构账号别名与经过审核的完整 URL。
#[derive(Clone)]
pub struct Grant {
    pub model: Model,
    pub account: String,
    pub url: String,
}

pub struct Choice {
    pub version: u64,
    pub model: Model,
    pub origin: Origin,
    pub account: String,
    pub url: String,
    pub requested: Reasoning,
    pub effective: ResolvedReasoning,
}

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

pub struct Ticket(Preview);

/// 仅供本地模拟收件器检查，含合成正文。
pub struct Packet {
    pub account: String,
    pub url: String,
    pub body: Value,
}

pub struct Host {
    settings: Settings,
    grant: Option<Arc<Grant>>,
    version: u64,
    identity: Arc<()>,
    current: Option<Arc<Choice>>,
    started: bool,
}

impl Host {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            grant: None,
            version: 0,
            identity: Arc::new(()),
            current: None,
            started: false,
        }
    }

    pub fn replace(&mut self, settings: Settings) {
        self.revoke();
        self.settings = settings;
    }

    pub fn authorize(&mut self, grant: Grant) {
        self.cancel();
        self.grant = Some(Arc::new(grant));
    }

    pub fn revoke(&mut self) {
        self.cancel();
        self.grant = None;
    }

    pub fn cancel(&mut self) {
        self.identity = Arc::new(());
    }

    pub fn current(&self) -> Option<&Choice> {
        self.current.as_deref()
    }

    pub fn preview(
        &mut self,
        draft: Option<&ModelId>,
        requested: Reasoning,
        text: &str,
    ) -> Result<Preview, Error> {
        self.cancel();
        if text.len() > 65_536 {
            return Err(CallError::Limit.into());
        }
        if text.trim().is_empty() {
            return Err(CallError::InvalidInput.into());
        }
        let (model, origin) = self.settings.pick(draft)?;
        let grant = self.grant.as_ref().ok_or(CallError::Authentication)?;
        let context = Context::user(text);
        let generation = Generation {
            reasoning: requested,
            ..Generation::default()
        };
        let request = || first_request(model, &context, &generation);
        let effective = HttpAdapter::preflight(request())?;
        prepare(grant, request())?;
        self.version = self.version.checked_add(1).ok_or(CallError::Limit)?;
        let choice = Choice {
            version: self.version,
            model: model.clone(),
            origin,
            account: grant.account.clone(),
            url: grant.url.clone(),
            requested: generation.reasoning,
            effective,
        };
        Ok(Preview {
            identity: self.identity.clone(),
            choice: Arc::new(choice),
            text: text.into(),
        })
    }

    fn check(&self, preview: &Preview) -> Result<(), Error> {
        if !Arc::ptr_eq(&self.identity, &preview.identity) {
            return Err(Error::Stale);
        }
        Ok(())
    }

    pub fn reject(&mut self, preview: Preview) -> Result<(), Error> {
        self.check(&preview)?;
        self.cancel();
        Ok(())
    }

    /// 同步回调仅模拟偏好保存结果，只接收完整模型名。测试中不写入真实设置。
    pub fn confirm(
        &mut self,
        preview: Preview,
        save: impl FnOnce(&ModelId) -> io::Result<()>,
    ) -> Result<(Ticket, Result<(), io::ErrorKind>), Error> {
        self.check(&preview)?;
        self.current = Some(preview.choice.clone());
        let result = save(preview.choice.model.id()).map_err(|e| e.kind());
        Ok((Ticket(preview), result))
    }

    pub fn start_first(
        &mut self,
        ticket: Ticket,
        receive: impl FnOnce(Packet),
    ) -> Result<(), Error> {
        let Ticket(p) = ticket;
        self.check(&p)?;
        if self.started {
            return Err(Error::Started);
        }
        let grant = self.grant.as_ref().ok_or(CallError::Authentication)?;
        let generation = Generation {
            reasoning: p.choice.requested.clone(),
            ..Generation::default()
        };
        let body = prepare(
            grant,
            first_request(&p.choice.model, &Context::user(p.text), &generation),
        )?;
        self.started = true;
        receive(Packet {
            account: grant.account.clone(),
            url: grant.url.clone(),
            body,
        });
        Ok(())
    }
}

fn first_request<'a>(
    model: &'a Model,
    context: &'a Context,
    generation: &'a Generation,
) -> Request<'a> {
    Request {
        model,
        context,
        generation,
        streaming: false,
        schema: None,
    }
}

fn prepare(grant: &Arc<Grant>, request: Request<'_>) -> Result<Value, CallError> {
    let approved = Arc::downgrade(grant);
    let adapter = HttpAdapter::api_key(&grant.model, "synthetic")?.with_authorization(
        &grant.account,
        move |m, url, id| {
            approved
                .upgrade()
                .is_some_and(|g| m == &g.model && url == g.url && id == g.account)
        },
    )?;
    let mut packet = adapter.prepare(request)?;
    Ok(packet.get_mut("body").ok_or(CallError::Protocol)?.take())
}
