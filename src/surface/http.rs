use super::*;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{
    Method, Request as HttpRequest, Response, StatusCode as Status,
    body::{Bytes, Incoming},
    header::{self, HeaderMap},
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::TokioIo;
use std::{
    convert::Infallible,
    sync::Mutex,
    time::{Duration, Instant},
};
use tokio::{
    net::TcpListener,
    task::{JoinHandle, JoinSet},
};

type Reply = Response<Full<Bytes>>;
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";
const JSON: &str = "application/json";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ticket {
    code: String,
}
enum Access {
    Waiting(String, Instant),
    Bound(String, Instant),
    Expired,
}
impl Access {
    fn expire(&mut self, now: Instant) -> bool {
        if matches!(self, Self::Waiting(_,t)|Self::Bound(_,t) if now>=*t) {
            *self = Self::Expired;
            true
        } else {
            false
        }
    }
    fn bind(&mut self, code: &str, now: Instant) -> Option<String> {
        if !matches!(self,Self::Waiting(key,t) if now<*t && code==key) {
            return None;
        }
        let token = Uuid::new_v4().to_string();
        *self = Self::Bound(format!("Bearer {token}"), now + Duration::from_secs(1800));
        Some(token)
    }
    fn allows(&self, token: &str, now: Instant) -> bool {
        matches!(self,Self::Bound(key,t) if now<*t && token==key)
    }
}
pub(super) struct Hub {
    host: String,
    origin: String,
    access: Mutex<Access>,
    rpc: Mutex<()>,
    client: Client,
    info: Info,
}
impl Hub {
    pub(super) fn new(host: String, code: String, client: Client, info: Info) -> Self {
        Self {
            origin: format!("http://{host}"),
            host,
            rpc: Mutex::new(()),
            client,
            info,
            access: Mutex::new(Access::Waiting(
                code,
                Instant::now() + Duration::from_secs(120),
            )),
        }
    }
    pub(super) fn drain(&self) -> std::result::Result<(), Error> {
        // An aborted connection can leave a blocking dispatch running. Invalidate
        // admission first, then wait without holding the ticket lock.
        let closed = self
            .access
            .lock()
            .map(|mut a| *a = Access::Expired)
            .map_err(|_| Error::Unavailable);
        let _guard = self.rpc.lock().map_err(|_| Error::Unavailable)?;
        closed
    }
    fn revoke(c: &Client) {
        if c.cancel().is_err() {
            let _ = crate::output(
                std::io::stderr(),
                format_args!("会话已过期，无法再控制任务，请重开并核实记录。\n"),
            );
        }
    }
    fn expire(&self) -> Option<JoinHandle<()>> {
        if !self.access.lock().ok()?.expire(Instant::now()) {
            return None;
        }
        let c = self.client.clone();
        Some(tokio::task::spawn_blocking(move || Self::revoke(&c)))
    }
    fn dispatch(&self, path: &str, h: &HeaderMap, bytes: &[u8]) -> Reply {
        if path == "/v1/bind" {
            if h.contains_key(header::AUTHORIZATION) {
                return reject(Status::FORBIDDEN);
            }
            let Ok(ticket) = serde_json::from_slice::<Ticket>(bytes) else {
                return reject(Status::BAD_REQUEST);
            };
            let Ok(mut a) = self.access.lock() else {
                return reject(Status::SERVICE_UNAVAILABLE);
            };
            return match a.bind(&ticket.code, Instant::now()) {
                Some(t) => respond(Status::OK, JSON, json!({"token":t}).to_string()),
                None => reject(Status::FORBIDDEN),
            };
        }
        self.with_lease(h, || {
            let req = serde_json::from_slice(bytes).map_err(|_| Error::Invalid)?;
            apply(&self.client, &self.info, req)
        })
    }
    fn with_lease(
        &self,
        h: &HeaderMap,
        call: impl FnOnce() -> std::result::Result<Value, Error>,
    ) -> Reply {
        let valid = || {
            self.access
                .lock()
                .is_ok_and(|a| a.allows(one(h, header::AUTHORIZATION), Instant::now()))
        };
        if !valid() {
            return reject(Status::FORBIDDEN);
        }
        // One page serializes its requests. Never queue an action behind slow disk I/O.
        let Ok(_guard) = self.rpc.try_lock() else {
            return reject(Status::CONFLICT);
        };
        if !valid() {
            return reject(Status::FORBIDDEN);
        }
        let result = call();
        // A previously admitted operation may finish during expiry. Never return
        // its data; cancellation is idempotent and the journal records real effects.
        if !valid() {
            Self::revoke(&self.client);
            return reject(Status::FORBIDDEN);
        }
        match result {
            Ok(v) => respond(Status::OK, JSON, v.to_string()),
            Err(Error::Invalid) => reject(Status::BAD_REQUEST),
            Err(Error::Denied | Error::Closed) => reject(Status::FORBIDDEN),
            Err(Error::Unavailable) => reject(Status::SERVICE_UNAVAILABLE),
            Err(_) => reject(Status::CONFLICT),
        }
    }
    async fn handle(self: Arc<Self>, req: HttpRequest<Incoming>) -> Reply {
        let (r, body) = req.into_parts();
        let path = r.uri.path();
        if one(&r.headers, header::HOST) != self.host
            || r.uri.authority().is_some()
            || r.uri.query().is_some()
        {
            return reject(Status::FORBIDDEN);
        }
        if r.method == Method::GET {
            return page_resource(path);
        }
        if r.method != Method::POST
            || !matches!(path, "/v1/bind" | "/v1/rpc")
            || one(&r.headers, header::ORIGIN) != self.origin
            || one(&r.headers, header::CONTENT_TYPE) != JSON
        {
            return reject(Status::FORBIDDEN);
        }
        let Ok(data) = Limited::new(body, 128 * 1024).collect().await else {
            return reject(Status::PAYLOAD_TOO_LARGE);
        };
        tokio::task::spawn_blocking(move || {
            self.dispatch(r.uri.path(), &r.headers, &data.to_bytes())
        })
        .await
        .unwrap_or_else(|_| reject(Status::SERVICE_UNAVAILABLE))
    }
}
fn page_resource(path: &str) -> Reply {
    let (kind, source) = match path {
        "/" => (
            "text/html; charset=utf-8",
            include_str!("../../web/index.html"),
        ),
        "/style.css" => ("text/css", include_str!("../../web/style.css")),
        "/app.mjs" => ("text/javascript", include_str!("../../web/app.mjs")),
        "/actions.mjs" => ("text/javascript", include_str!("../../web/actions.mjs")),
        _ => return reject(Status::NOT_FOUND),
    };
    respond(Status::OK, kind, source)
}

fn one(h: &HeaderMap, field: header::HeaderName) -> &str {
    let mut values = h.get_all(field).iter();
    match (values.next(), values.next()) {
        (Some(v), None) => v.to_str().unwrap_or_default(),
        _ => "",
    }
}
fn respond(status: Status, mime: &'static str, body: impl Into<Bytes>) -> Reply {
    let mut res = Response::new(Full::new(body.into()));
    *res.status_mut() = status;
    for (k, v) in [
        (header::CONTENT_TYPE, mime),
        (header::CONTENT_SECURITY_POLICY, CSP),
        (header::CACHE_CONTROL, "no-store"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::X_FRAME_OPTIONS, "DENY"),
    ] {
        res.headers_mut()
            .insert(k, header::HeaderValue::from_static(v));
    }
    res
}
fn reject(status: Status) -> Reply {
    respond(status, JSON, "{}")
}
pub(super) async fn serve(
    socket: TcpListener,
    hub: Arc<Hub>,
    mut stop: tokio::sync::oneshot::Receiver<()>,
) -> Option<JoinHandle<()>> {
    let mut expiry = None;
    let mut jobs = JoinSet::new();
    let mut tick = tokio::time::interval(Duration::from_millis(250));
    loop {
        tokio::select! {
            biased;
            _ = &mut stop => return expiry,
            _ = tick.tick(), if expiry.is_none() => expiry = hub.expire(),
            Some(_)=jobs.join_next()=>{},
            incoming=socket.accept(),if jobs.len()<16=>{
                let Ok((stream,_))=incoming else{tokio::time::sleep(Duration::from_millis(100)).await;continue};
                let h=hub.clone();
                jobs.spawn(async move{
                    let service=service_fn(move|req|{
                        let h=h.clone();
                        async move{Ok::<_,Infallible>(h.handle(req).await)}
                    });
                    let conn=http1::Builder::new().keep_alive(false).max_buf_size(32768)
                        .serve_connection(TokioIo::new(stream),service);
                    let _=tokio::time::timeout(Duration::from_secs(12),conn).await;
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expire_before_bind_and_during_use() {
        let now = Instant::now();
        let mut a = Access::Waiting("one".into(), now + Duration::from_secs(1));
        assert!(a.bind("one", now + Duration::from_secs(1)).is_none());
        let key = a.bind("one", now).unwrap();
        assert!(a.bind("one", now).is_none());
        assert!(!a.allows(&key, now));
        let bearer = format!("Bearer {key}");
        assert!(a.allows(&bearer, now));
        let later = now + Duration::from_secs(1800);
        assert!(!a.allows(&bearer, later));
        assert!(a.expire(later));
        assert!(!a.expire(later));
        assert!(!a.allows(&bearer, now))
    }
    fn fixture() -> (
        tempfile::TempDir,
        loushang::apphost::App,
        Arc<Hub>,
        HeaderMap,
    ) {
        use crate::launcher::{self, Args};
        use clap::Parser;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        crate::exercise::create(&root).unwrap();
        let args = Args::parse_from([
            "loushang",
            "web",
            "--exercise",
            "--root",
            root.to_str().unwrap(),
            "--state",
            dir.path().join("state").to_str().unwrap(),
        ]);
        let (app, info) = launcher::open(&args).unwrap();
        let hub = Hub::new(
            "127.0.0.1:9999".into(),
            "ticket".into(),
            app.take_control().unwrap(),
            info,
        );
        let hub = Arc::new(hub);
        let token = hub
            .access
            .lock()
            .unwrap()
            .bind("ticket", Instant::now())
            .unwrap();
        let mut headers = HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            format!("Bearer {token}").parse().unwrap(),
        );
        (dir, app, hub, headers)
    }

    #[tokio::test]
    async fn shutdown_seals_admission_and_drains_before_the_final_query() {
        use loushang::apphost::InteractionEnd;
        let (_dir, app, hub, headers) = fixture();
        let (started, ready) = tokio::sync::oneshot::channel();
        let (release, wait) = std::sync::mpsc::channel();
        let active = hub.clone();
        let auth = headers.clone();
        let rpc = tokio::task::spawn_blocking(move || {
            active.with_lease(&auth, || {
                started.send(()).unwrap();
                wait.recv_timeout(Duration::from_secs(5)).unwrap();
                active.client.send("task", "慢响应")?;
                Ok(json!({"fresh":true}))
            })
        });
        ready.await.unwrap();
        let closing = hub.clone();
        let drain = tokio::task::spawn_blocking(move || closing.drain());
        tokio::time::timeout(Duration::from_secs(2), async {
            while !matches!(*hub.access.lock().unwrap(), Access::Expired) {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert!(!drain.is_finished());
        let denied = hub.dispatch("/v1/rpc", &headers, br#"{"op":"cancel"}"#);
        assert_eq!(denied.status(), Status::FORBIDDEN);
        release.send(()).unwrap();
        drain.await.unwrap().unwrap();
        assert_eq!(
            hub.client.interaction_end(0),
            Ok(InteractionEnd::Incomplete)
        );
        let reply = rpc.await.unwrap();
        assert_eq!(reply.status(), Status::FORBIDDEN);
        assert_eq!(reply.into_body().collect().await.unwrap().to_bytes(), "{}");
        let _new_owner = app.take_control().unwrap();
        assert_eq!(hub.client.interaction_end(0), Err(Error::Denied));
        app.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn expiry_revokes_pending_even_with_busy_rpc() {
        let (_dir, app, hub, headers) = fixture();
        let rpc = |body: &[u8]| hub.dispatch("/v1/rpc", &headers, body).status();
        assert_eq!(rpc(br#"{"op":"send","id":"new","text":"fix"}"#), Status::OK);
        let hub = &hub;
        let wait = |pending: bool| {
            tokio::time::timeout(Duration::from_secs(3), async move {
                loop {
                    let phase = hub.client.view(0).unwrap().phase;
                    if matches!(
                        (pending, phase),
                        (true, Phase::Pending(_)) | (false, Phase::Idle)
                    ) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
        };
        wait(true).await.unwrap();
        let Phase::Pending(n) = hub.client.view(0).unwrap().phase else {
            panic!()
        };
        let approval = json!({"op":"approve","id":n,"allow":true}).to_string();
        let task = Arc::clone(hub);
        let auth = headers.clone();
        let (started, ready) = tokio::sync::oneshot::channel();
        let (release, blocked) = std::sync::mpsc::channel();
        let slow = tokio::task::spawn_blocking(move || {
            task.with_lease(&auth, || {
                let view = apply(&task.client, &task.info, Request::View { after: 0 })?;
                assert_eq!(view["proposal"], n);
                started.send(()).unwrap();
                blocked.recv_timeout(Duration::from_secs(6)).unwrap();
                Ok(view)
            })
        });
        ready.await.unwrap();
        {
            assert_eq!(rpc(approval.as_bytes()), Status::CONFLICT);
            let mut access = hub.access.lock().unwrap();
            let Access::Bound(_, t) = &mut *access else {
                panic!()
            };
            *t = Instant::now();
            drop(access);
            assert_eq!(rpc(approval.as_bytes()), Status::FORBIDDEN);
            hub.expire();
            assert!(matches!(*hub.access.lock().unwrap(), Access::Expired));
        }
        wait(false).await.unwrap();
        assert_eq!(hub.client.approve(n, true), Err(Error::Stale));
        assert!(hub.client.view(0).unwrap().preview.is_none());
        release.send(()).unwrap();
        let result = slow.await.unwrap();
        assert_eq!(result.status(), Status::FORBIDDEN);
        assert_eq!(result.into_body().collect().await.unwrap().to_bytes(), "{}");
        assert_eq!(rpc(approval.as_bytes()), Status::FORBIDDEN);
        assert!(
            hub.client
                .view(0)
                .unwrap()
                .lines
                .iter()
                .any(|l| l.kind == "user" && l.text == "fix")
        );
        assert!(
            !hub.client
                .view(0)
                .unwrap()
                .lines
                .iter()
                .any(|l| l.kind == "result" || l.kind == "failed")
        );
        app.shutdown().await.unwrap();
    }
}
