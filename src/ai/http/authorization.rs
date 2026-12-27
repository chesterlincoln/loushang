//! Authorization belongs to the host. Only the HTTP adapter knows the final URL.
use super::*;

struct Authorized<F> {
    http: HttpAdapter,
    url: url::Url,
    account: String,
    allow: F,
}

impl HttpAdapter {
    /// Ask the trusted host about this model, canonical request URL and account
    /// on every preparation (including previews) and again just before submission.
    ///
    /// Use 1–128 ASCII letters, digits, dots, underscores or hyphens for the account.
    /// It must match any explicit account header and never adds one. Set the
    /// optional request ID before calling this method.
    ///
    /// Capture the grant for this exact credential. Check its generation, expiry,
    /// revocation and approved target without blocking. Return false on uncertainty.
    /// Denial returns [CallError::Authentication]. A later revocation cannot undo
    /// an admitted submission. Reauthorization requires a new adapter.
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
        Ok(Authorized {
            url: url::Url::parse(&self.endpoint).map_err(|_| Auth)?,
            http: self,
            account: account.to_owned(),
            allow,
        })
    }
}

#[async_trait::async_trait]
impl<F> Adapter for Authorized<F>
where
    F: Fn(&Model, &str, &str) -> bool + Send + Sync,
{
    fn supports_assistant_text(&self) -> bool {
        self.http.supports_assistant_text()
    }

    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        self.http.prepare_if(request, || {
            (self.allow)(&self.http.model, self.url.as_str(), &self.account)
        })
    }

    async fn send(&self, prepared: &Value, out: &Output) -> Result<(), CallError> {
        self.http
            .send_if(prepared, out, |request| {
                let accounts = request.headers().get_all("chatgpt-account-id");
                request.url() == &self.url
                    && accounts.iter().eq(self.http.account.iter())
                    && (self.allow)(&self.http.model, request.url().as_str(), &self.account)
            })
            .await
    }
}
