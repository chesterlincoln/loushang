//! Credentials never enter the prepared request or a redirect.
use super::*;
use CallError::{Authentication as Auth, Protocol as Invalid};
use reqwest::{
    Client,
    header::{CONTENT_TYPE, HeaderName, HeaderValue},
};
use serde_json::{Value, json};
mod authorization;
mod decode;
mod prepare;
mod sse;
const RESPONSE_LIMIT: usize = 8 * 1024 * 1024;

pub struct HttpAdapter {
    model: Model,
    endpoint: String,
    auth: (HeaderName, HeaderValue),
    account: Option<HeaderValue>,
    request_id: Option<HeaderValue>,
    #[cfg(test)]
    probe: tests::SubmissionProbe,
}

fn opaque_id(value: &str) -> Option<HeaderValue> {
    if !(1..=128).contains(&value.len())
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
    {
        return None;
    }
    let mut header = HeaderValue::from_str(value).ok()?;
    header.set_sensitive(true);
    Some(header)
}

fn auth_scheme(model: &Model, bearer: bool) -> Result<(&str, &str), CallError> {
    Ok(match (model.authentication(), bearer) {
        (Authentication::ApiKey { header, prefix, .. }, false) => {
            (header.as_str(), prefix.as_str())
        }
        (Authentication::OAuthBearer, true) | (Authentication::Explicit, true) => {
            ("Authorization", "Bearer ")
        }
        (Authentication::Explicit, false) if model.protocol() == Protocol::AnthropicMessages => {
            ("x-api-key", "")
        }
        (Authentication::Explicit, false) => ("Authorization", "Bearer "),
        _ => return Err(Auth),
    })
}

fn encode_body(body: &Value) -> Result<Vec<u8>, CallError> {
    let bytes = serde_json::to_vec(body).map_err(|_| CallError::InvalidInput)?;
    if bytes.len() > 16 * 1024 * 1024 {
        return Err(CallError::Limit);
    }
    Ok(bytes)
}

impl HttpAdapter {
    /// Bind an already authorized account and token to the built-in OpenAI coding route.
    /// The host must verify account ownership and isolate history before constructing this adapter.
    pub fn bearer_with_account(
        model: &Model,
        token: impl Into<String>,
        account_id: &str,
    ) -> Result<Self, CallError> {
        if model.source() != ModelSource::Builtin
            || model.protocol() != Protocol::OpenAiResponses
            || model.id().provider() != "openai"
            || model.id().endpoint() != "coding-responses"
            || !matches!(model.authentication(), Authentication::OAuthBearer)
        {
            return Err(Auth);
        }
        let mut adapter = Self::bearer(model, token)?;
        adapter.account = Some(opaque_id(account_id).ok_or(Auth)?);
        Ok(adapter)
    }

    /// Bind X-Request-ID for one logical call. Reusing the adapter repeats this ID.
    /// This is transport metadata, not an idempotency guarantee.
    pub fn with_request_id(mut self, id: &str) -> Result<Self, CallError> {
        if self.request_id.is_some() {
            return Err(CallError::InvalidInput);
        }
        self.request_id = Some(opaque_id(id).ok_or(CallError::InvalidInput)?);
        Ok(self)
    }

    pub fn api_key(model: &Model, key: impl Into<String>) -> Result<Self, CallError> {
        Self::new(model, key.into(), false)
    }
    pub fn bearer(model: &Model, token: impl Into<String>) -> Result<Self, CallError> {
        Self::new(model, token.into(), true)
    }

    pub(super) fn from_env(model: &Model) -> Result<Self, CallError> {
        let Authentication::ApiKey { variables, .. } = model.authentication() else {
            return Err(Auth);
        };
        if let Some(name) = model
            .transport
            .as_ref()
            .and_then(|t| t.base_url_env.as_ref())
            && let Some(value) = std::env::var_os(name)
            && value != model.base_url()
        {
            return Err(Auth);
        }
        let key = variables
            .iter()
            .filter_map(|v| std::env::var(v).ok())
            .find(|v| !v.is_empty())
            .ok_or(Auth)?;
        Self::api_key(model, key)
    }
    fn new(model: &Model, secret: String, bearer: bool) -> Result<Self, CallError> {
        if secret.is_empty() || !secret.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(Auth);
        }
        let (header, prefix) = auth_scheme(model, bearer)?;
        let mut value = HeaderValue::from_str(&format!("{prefix}{secret}")).map_err(|_| Auth)?;
        value.set_sensitive(true);
        let auth = (
            HeaderName::from_bytes(header.as_bytes()).map_err(|_| Auth)?,
            value,
        );
        let path = match model.protocol() {
            Protocol::OpenAiCompletions => "chat/completions",
            Protocol::OpenAiResponses => "responses",
            Protocol::AnthropicMessages => "v1/messages",
        };
        let endpoint = format!("{}/{path}", model.base_url().trim_end_matches('/'));
        Ok(Self {
            model: model.clone(),
            endpoint,
            auth,
            account: None,
            request_id: None,
            #[cfg(test)]
            probe: tests::SubmissionProbe::default(),
        })
    }

    fn headers(&self, body: &Value) -> Value {
        let mut h = self
            .model
            .transport
            .as_ref()
            .map(|t| json!(t.headers))
            .unwrap_or_else(|| json!({}));
        if self.model.protocol() == Protocol::AnthropicMessages {
            h["anthropic-version"] = json!("2023-06-01");
            if prepare::hint(&self.model, "fineGrainedTools") == true
                && body["stream"] == true
                && body["tools"]
                    .as_array()
                    .is_some_and(|tools| !tools.is_empty())
                && body["tool_choice"]["type"] != "none"
            {
                h["anthropic-beta"] = json!("fine-grained-tool-streaming-2025-05-14");
            }
        }
        h
    }

    fn build_request(
        &self,
        prepared: &Value,
        out: &Output,
    ) -> Result<(Client, reqwest::Request, bool), CallError> {
        if !out.is_frozen(prepared) {
            return Err(CallError::InvalidInput);
        }
        let body = &prepared["body"];
        let headers = self.headers(body);
        if headers != prepared["headers"] || body["model"] != self.model.upstream_id() {
            return Err(CallError::InvalidInput);
        }
        let streaming = body["stream"].as_bool().ok_or(CallError::InvalidInput)?;
        let client = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .https_only(!cfg!(test))
            .build()
            .map_err(|_| CallError::Unavailable)?;
        let request = self
            .request_headers(&client, &headers)?
            .body(encode_body(body)?)
            .build()
            .map_err(unconfirmed_error)?;
        Ok((client, request, streaming))
    }

    fn request_headers(
        &self,
        client: &Client,
        headers: &Value,
    ) -> Result<reqwest::RequestBuilder, CallError> {
        let mut request = client
            .post(&self.endpoint)
            .header(CONTENT_TYPE, "application/json")
            .header(self.auth.0.clone(), self.auth.1.clone());
        if let Some(value) = &self.account {
            request = request.header("chatgpt-account-id", value.clone());
        }
        if let Some(value) = &self.request_id {
            request = request.header("x-request-id", value.clone());
        }
        for (key, value) in headers.as_object().ok_or(Invalid)? {
            if !matches!(
                key.as_str(),
                "anthropic-version" | "anthropic-beta" | "OpenAI-Beta" | "originator"
            ) {
                return Err(Auth);
            }
            request = request.header(key, value.as_str().ok_or(Invalid)?);
        }
        Ok(request)
    }

    fn prepare_if(&self, r: Request<'_>, allow: impl FnOnce() -> bool) -> Result<Value, CallError> {
        let m = &self.model;
        if r.model != m || !allow() {
            return Err(Auth);
        }
        let (body, _) = prepare::checked_body(r)?;
        Ok(json!({"body":body,"headers":self.headers(&body)}))
    }

    async fn send_if(
        &self,
        prepared: &Value,
        out: &Output,
        allow: impl FnOnce(&reqwest::Request) -> bool,
    ) -> Result<(), CallError> {
        let (client, request, streaming) = self
            .build_request(prepared, out)
            .inspect_err(|_| out.report_transport(Transport::LocalFailure))?;
        #[cfg(test)]
        let request = self.probe.after_build(request);
        if !allow(&request) {
            out.report_transport(Transport::LocalFailure);
            return Err(Auth);
        }
        #[cfg(test)]
        self.probe.executing();
        let response = client
            .execute(request)
            .await
            .map_err(|e| net_error(e, out))?;
        let status = response.status().as_u16();
        out.report_transport(Transport::HttpStatus(status));
        check_status(status)?;
        let mut decoder = decode::Decoder::new(self.model.protocol(), out);
        if streaming {
            receive_stream(response, &mut decoder).await
        } else {
            decoder.full(read_json(response).await?).await
        }
    }
}

#[async_trait::async_trait]
impl Adapter for HttpAdapter {
    fn supports_assistant_text(&self) -> bool {
        true
    }

    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        self.prepare_if(r, || true)
    }

    async fn send(&self, prepared: &Value, out: &Output) -> Result<(), CallError> {
        self.send_if(prepared, out, |_| true).await
    }
}

fn check_status(status: u16) -> Result<(), CallError> {
    match status {
        200..=299 => Ok(()),
        401 | 403 => Err(Auth),
        429 | 503 => Err(CallError::Unavailable),
        408 | 500..=599 => Err(CallError::OutcomeUnknown),
        400..=499 => Err(CallError::InvalidInput),
        _ => Err(Invalid),
    }
}

async fn receive_stream(
    mut response: reqwest::Response,
    decoder: &mut decode::Decoder<'_>,
) -> Result<(), CallError> {
    let mut frames = sse::Frames::default();
    while let Some(chunk) = response.chunk().await.map_err(unconfirmed_error)? {
        if frames.receive(&chunk, decoder).await? {
            return Ok(());
        }
    }
    Err(Invalid)
}

async fn read_json(mut response: reqwest::Response) -> Result<Value, CallError> {
    let mut json = vec![];
    while let Some(chunk) = response.chunk().await.map_err(unconfirmed_error)? {
        if chunk.len() > RESPONSE_LIMIT - json.len() {
            return Err(CallError::Limit);
        }
        json.extend_from_slice(&chunk);
    }
    crate::ai::response_json::envelope(&json)
}

fn net_error(e: reqwest::Error, out: &Output) -> CallError {
    if e.is_connect() && !e.is_timeout() {
        out.report_transport(Transport::ConnectFailed);
        CallError::Unavailable
    } else {
        unconfirmed_error(e)
    }
}

// Preserve the existing error mapping for request construction and response reads.
// Neither failure is a refusal to connect.
fn unconfirmed_error(e: reqwest::Error) -> CallError {
    if e.is_timeout() {
        CallError::Timeout
    } else {
        CallError::OutcomeUnknown
    }
}

#[cfg(test)]
mod tests;
