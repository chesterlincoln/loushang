//! 单写者的选择与一次请求。账号仅为本地别名，不从模型声明推断。
use loushang::ai::*;
use std::sync::Arc;
#[path = "local.rs"]
mod local;
pub(super) use local::Inbox;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Account {
    Blue,
    Gold,
}

struct Selection {
    model: Model,
    account: Account,
    excerpts: bool,
}

pub(super) struct Host {
    current: Arc<Selection>,
    enabled: bool,
}

pub(super) struct Approved {
    at: Arc<Selection>,
    context: Context,
}

impl Host {
    pub(super) fn open(user: &str, account: Account, excerpts: bool) -> Result<Self, CatalogError> {
        let file = CatalogLayers {
            user: &[user],
            project: &[],
        }
        .build()?;
        let model = file.resolve("lab:west:writer")?.clone();
        Ok(Self {
            current: Arc::new(Selection {
                model,
                account,
                excerpts,
            }),
            enabled: true,
        })
    }

    pub(super) fn model(&self) -> &Model {
        &self.current.model
    }
    pub(super) fn account(&self) -> Account {
        self.current.account
    }

    pub(super) fn refresh(
        &mut self,
        user: &str,
        project: &[&str],
        account: Account,
        excerpts: bool,
    ) -> Result<(), CatalogError> {
        // 先暂停。重建失败时仍可查看上次选择，不能继续使用原许可。
        self.enabled = false;
        let candidate = CatalogLayers {
            user: &[user],
            project,
        }
        .build()?;
        let model = candidate.get(self.model().id())?.clone();
        self.current = Arc::new(Selection {
            model,
            account,
            excerpts,
        });
        self.enabled = true;
        Ok(())
    }

    /// 调用者已核对本次工作区、目的地、账号及授权的具体内容。
    pub(super) fn approve(
        &self,
        question: &str,
        excerpt: Option<&str>,
    ) -> Result<Approved, CallError> {
        if !self.enabled {
            return Err(CallError::Authentication);
        }
        let mut context = Context::user(question);
        if let Some(text) = excerpt {
            context
                .messages
                .insert(0, Message::AssistantText(text.into()));
        }
        Ok(Approved {
            at: self.current.clone(),
            context,
        })
    }

    pub(super) async fn start(
        &self,
        approved: Approved,
        inbox: &Inbox,
    ) -> Result<ReplyStream, CallError> {
        // 每次刷新都更换身份，即使恢复了原声明和账号。
        if !self.enabled || !Arc::ptr_eq(&self.current, &approved.at) {
            return Err(CallError::Authentication);
        }
        let adapter = local::Local(self.current.clone(), inbox.clone());
        stream(
            self.model(),
            approved.context,
            CallOptions::with_adapter(adapter),
        )
        .await
    }
}

pub(super) const PERSONAL: &str = "https://inference.example.org/v1";
pub(super) const PROJECT: &str = "https://other.example.org/v1";

pub(super) fn sample(url: &str) -> String {
    declaration("lab:west:writer", url)
}

/// 样本由消费方按公开格式组装。
pub(super) fn declaration(id: &str, url: &str) -> String {
    let protocol = match std::env::var("PROTOCOL").as_deref() {
        Ok("openai-responses") => "openai-responses",
        _ => "openai-completions",
    };
    serde_json::json!({"bindings":[{
        "id":id,"baseUrl":url,"protocol":protocol,"displayName":"Workshop",
        "capabilities":{
            "contextWindow":4096,"input":["text"],"output":["text"],
            "stream":true,"toolUse":false,"reasoning":true,
            "structuredOutput":false,"attachment":false,"temperature":true
        }
    }]})
    .to_string()
}
