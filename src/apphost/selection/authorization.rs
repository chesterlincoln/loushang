use crate::ai::{
    Adapter, CallError, Context, Generation, HttpAdapter, Model, Reasoning, Request,
    ResolvedReasoning,
};
use std::sync::Arc;

// 凭证和复核回调只由宿主持有。排队票据不保留凭证，不能带走发送能力。
pub(super) struct Grant {
    pub(super) account: String,
    pub(super) url: String,
    adapter: Box<dyn Adapter>,
    active: Arc<dyn Fn() -> bool + Send + Sync>,
}

impl Grant {
    pub(super) fn new(
        http: HttpAdapter,
        account: &str,
        url: &str,
        active: impl Fn() -> bool + Send + Sync + 'static,
    ) -> Result<Self, CallError> {
        let active = Arc::new(active);
        let valid = active.clone();
        let expected = url.to_owned();
        // HTTP 准备先核完整 Model，再把已绑定账号和实际 URL 交给此回调。
        let adapter =
            http.with_authorization(account, move |_, actual, _| actual == expected && valid())?;
        Ok(Self {
            account: account.to_owned(),
            url: url.to_owned(),
            adapter: Box::new(adapter),
            active,
        })
    }

    pub(super) fn active(&self) -> bool {
        (self.active)()
    }

    pub(super) fn prepare(
        &self,
        model: &Model,
        reasoning: &Reasoning,
        text: &str,
    ) -> Result<ResolvedReasoning, CallError> {
        let generation = Generation {
            reasoning: reasoning.clone(),
            ..Generation::default()
        };
        let context = Context::user(text);
        let request = || Request {
            model,
            context: &context,
            generation: &generation,
            streaming: false,
            schema: None,
        };
        let effective = HttpAdapter::preflight(request())?;
        self.adapter.prepare(request())?;
        Ok(effective)
    }
}
