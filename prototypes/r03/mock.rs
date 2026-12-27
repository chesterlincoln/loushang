//! Design prototype, attached only to an isolated copy of ai::http.
use super::*;

struct Checked<F> {
    inner: HttpAdapter,
    url: url::Url,
    account: String,
    allow: F,
}

impl HttpAdapter {
    pub fn with_authorization<F>(
        self,
        account: &str,
        allow: F,
    ) -> Result<impl Adapter + use<F>, CallError>
    where
        F: Fn(&Model, &str, &str) -> bool + Send + Sync + 'static,
    {
        let id = opaque_id(account).ok_or(Auth)?;
        if self.account.as_ref().is_some_and(|header| header != id) {
            return Err(Auth);
        }
        Ok(Checked {
            url: url::Url::parse(&self.endpoint).map_err(|_| Auth)?,
            inner: self,
            account: account.to_owned(),
            allow,
        })
    }
}

impl<F: Fn(&Model, &str, &str) -> bool> Checked<F> {
    fn check(&self) -> Result<(), CallError> {
        (self.allow)(&self.inner.model, self.url.as_str(), &self.account)
            .then_some(())
            .ok_or(Auth)
    }
}

#[async_trait::async_trait]
impl<F> Adapter for Checked<F>
where
    F: Fn(&Model, &str, &str) -> bool + Send + Sync,
{
    fn supports_assistant_text(&self) -> bool {
        self.inner.supports_assistant_text()
    }

    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        if request.model != &self.inner.model {
            return Err(Auth);
        }
        self.check()?;
        self.inner.prepare(request)
    }

    async fn send(&self, prepared: &Value, out: &Output) -> Result<(), CallError> {
        self.check()
            .inspect_err(|_| out.report_transport(Transport::LocalFailure))?;
        self.inner.send(prepared, out).await
    }
}
