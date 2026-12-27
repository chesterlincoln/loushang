use super::{Anthropic, Chat, Responses, model, peer};
use crate::ai::*;
use serde_json::{Value, json};
use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{io::AsyncWriteExt, net::TcpListener, time::timeout};

#[derive(Default)]
struct Witness {
    ids: Mutex<Vec<String>>,
    attempts: Mutex<Vec<u16>>,
    confirmations: Mutex<Vec<(u16, Result<Stop, CallError>)>>,
    transport: Mutex<Vec<Vec<Transport>>>,
}
#[async_trait::async_trait]
impl Recorder for Witness {
    async fn record(&self, p: Prepared<'_>) -> Result<(), CallError> {
        self.ids.lock().unwrap().push(p.call_id.to_owned());
        self.attempts.lock().unwrap().push(p.attempt);
        Ok(())
    }
    fn finished(&self, o: Outcome<'_>) {
        self.ids.lock().unwrap().push(o.call_id.to_owned());
        self.confirmations
            .lock()
            .unwrap()
            .push((o.attempts, o.result));
    }
    fn finished_with_transport(&self, o: Outcome<'_>, attempts: &[Transport]) {
        self.transport.lock().unwrap().push(attempts.to_vec());
        self.finished(o);
    }
}

impl Witness {
    fn observe(adapter: impl Adapter + 'static) -> (CallOptions, Arc<Self>) {
        let witness = Arc::new(Self::default());
        let mut opts = CallOptions::with_adapter(adapter);
        opts.recorder = Some(witness.clone());
        opts.max_attempts = 2;
        opts.timeout = peer::WAIT;
        (opts, witness)
    }

    fn assert_finished(&self, result: Result<Stop, CallError>, facts: &[Transport]) {
        let n = facts.len() as u16;
        assert_eq!(*self.confirmations.lock().unwrap(), [(n, result)]);
        assert_eq!(*self.transport.lock().unwrap(), [facts.to_vec()]);
        assert_eq!(*self.attempts.lock().unwrap(), (1..=n).collect::<Vec<_>>());
        let ids = self.ids.lock().unwrap();
        assert_eq!(ids.len(), facts.len() + 1);
        assert!(ids.iter().all(|id| !id.is_empty() && id == &ids[0]));
    }
}

fn adapter(m: &Model, address: SocketAddr) -> HttpAdapter {
    let mut a = HttpAdapter::api_key(m, "offline").unwrap();
    a.endpoint = format!("http://{address}/fixture");
    a
}

async fn interrupted(
    api: Protocol,
    streaming: bool,
    response: &[u8],
    fact: Transport,
) -> (usize, CallError) {
    timeout(
        Duration::from_secs(10),
        interrupt_and_count(api, streaming, response, fact),
    )
    .await
    .expect("interruption scenario timed out")
}

async fn interrupt_and_count(
    api: Protocol,
    streaming: bool,
    response: &[u8],
    fact: Transport,
) -> (usize, CallError) {
    let m = model(api);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (opts, witness) = Witness::observe(adapter(&m, listener.local_addr().unwrap()));
    let (finish, mut end) = tokio::sync::oneshot::channel::<()>();
    let server = async {
        let mut n = 0;
        while timeout(
            peer::WAIT,
            raw_reply(&listener, streaming, response, &mut end),
        )
        .await
        .expect("retry exchange timed out")
        {
            n += 1;
        }
        n
    };
    let send = async {
        let ctx = Context::user("hello");
        let result = if streaming {
            stream(&m, ctx, opts).await.unwrap().finish().await
        } else {
            complete(&m, ctx, opts).await
        };
        let error = result.unwrap_err();
        finish.send(()).unwrap();
        error
    };
    let (n, error) = tokio::join!(server, send);
    witness.assert_finished(Err(error.clone()), &vec![fact; n]);
    (n, error)
}

#[tokio::test]
async fn no_replay_when_the_receiver_read_the_post_and_then_disappeared() {
    for api in [Chat, Responses, Anthropic] {
        for streaming in [false, true] {
            for (response, fact) in [
                ("", Transport::Unknown),
                (
                    "HTTP/1.1 200 OK\r\nContent-Length: 900\r\n\r\n{",
                    Transport::HttpStatus(200),
                ),
            ] {
                assert_eq!(
                    interrupted(api, streaming, response.as_bytes(), fact).await,
                    (1, CallError::OutcomeUnknown),
                    "{api} stream={streaming} {fact:?}"
                );
            }
        }
    }
}
#[tokio::test]
async fn explicit_rejection_and_ambiguous_status_have_distinct_retry_semantics() {
    for status in [408, 429, 500, 502, 503, 504, 599] {
        let reply = format!("HTTP/1.1 {status} service\r\nContent-Length: 7\r\n\r\nprivate");
        let expected = match status {
            429 | 503 => (2, CallError::Unavailable),
            _ => (1, CallError::OutcomeUnknown),
        };
        for streaming in [false, true] {
            assert_eq!(
                interrupted(
                    Chat,
                    streaming,
                    reply.as_bytes(),
                    Transport::HttpStatus(status)
                )
                .await,
                expected,
                "{status} stream={streaming}"
            );
        }
    }
}

#[tokio::test]
async fn refused_connection_is_distinct_from_a_lost_reply() {
    let m = model(Chat);
    // Reserve a port without listening. No other process can accept this request.
    let socket = tokio::net::TcpSocket::new_v4().unwrap();
    socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let (opts, witness) = Witness::observe(adapter(&m, socket.local_addr().unwrap()));
    assert_eq!(
        complete(&m, Context::user("hi"), opts).await,
        Err(CallError::Unavailable)
    );
    witness.assert_finished(Err(CallError::Unavailable), &[Transport::ConnectFailed; 2]);
}

#[tokio::test]
async fn changed_payload_fails_locally_before_connecting() {
    let m = model(Chat);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let changed = super::Tamper(adapter(&m, listener.local_addr().unwrap()));
    let (opts, witness) = Witness::observe(changed);
    tokio::select! {
        biased;
        _ = listener.accept() => panic!("unexpected connection"),
        reply = complete(&m, Context::user("hi"), opts) => {
            assert_eq!(reply, Err(CallError::InvalidInput));
        }
    }
    witness.assert_finished(Err(CallError::InvalidInput), &[Transport::LocalFailure]);
}

#[tokio::test]
async fn invalid_body_preserves_the_response_status() {
    let malformed = b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\n{";
    for streaming in [false, true] {
        assert_eq!(
            interrupted(Chat, streaming, malformed, Transport::HttpStatus(200)).await,
            (1, CallError::Protocol)
        );
    }
}

#[tokio::test]
async fn cancellation_after_first_delta_preserves_status_and_releases_socket() {
    let m = model(Chat);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (opts, witness) = Witness::observe(adapter(&m, listener.local_addr().unwrap()));
    let cancel = opts.cancellation.clone();
    let client = async {
        let mut events = stream(&m, Context::user("hi"), opts).await.unwrap();
        assert_eq!(events.next().await, Some(Event::Text("a".into())));
        cancel.cancel();
        assert_eq!(events.finish().await, Err(CallError::Cancelled));
    };
    tokio::join!(client, peer::wait_for_disconnect(listener, Chat));
    witness.assert_finished(Err(CallError::Cancelled), &[Transport::HttpStatus(200)]);
}

#[tokio::test]
async fn structured_success_keeps_both_response_statuses_in_order() {
    let m = model(Responses);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (opts, witness) = Witness::observe(adapter(&m, listener.local_addr().unwrap()));
    let schema = json!({
        "type":"object", "required":["ok"], "properties":{"ok":{"type":"boolean"}},
        "additionalProperties":false
    });
    let server = async {
        let body = json!({
            "status":"completed", "usage":{"output_tokens":7},
            "output":[{"type":"message","content":[{"type":"output_text","text":r#"{"ok":true}"#}]}]
        });
        let (_, first) = peer::serve(&listener, "503 Unavailable", "").await;
        let (_, second) = peer::serve(&listener, "200 OK", &body.to_string()).await;
        assert_eq!(first, second);
        let sent: Value = serde_json::from_slice(&second).unwrap();
        assert_eq!(sent["stream"], false);
        assert_eq!(sent["text"]["format"]["schema"], schema);
    };
    let client = complete_structured(&m, Context::user("verify"), schema.clone(), opts);
    let ((), result) = tokio::join!(server, client);
    let answer = result.unwrap();
    assert_eq!(answer.value, json!({"ok":true}));
    assert_eq!(answer.reply.usage.output, Some(7));
    witness.assert_finished(
        Ok(Stop::Complete),
        &[Transport::HttpStatus(503), Transport::HttpStatus(200)],
    );
}

// End can stop waiting for another client, but cannot hide a started exchange.
async fn raw_reply(
    listener: &TcpListener,
    streaming: bool,
    reply: &[u8],
    end: &mut tokio::sync::oneshot::Receiver<()>,
) -> bool {
    let (mut c, _) = tokio::select! {
        r=listener.accept()=>r.unwrap(),
        _=end=>return false,
    };
    let (_, body) = peer::capture(&mut c).await.unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&body).unwrap()["stream"],
        streaming
    );
    c.write_all(reply).await.unwrap();
    c.shutdown().await.unwrap();
    true
}

#[tokio::test]
async fn oversized_request_requires_immediate_rejection() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut client = tokio::net::TcpStream::connect(listener.local_addr().unwrap())
        .await
        .unwrap();
    client
        .write_all(b"POST / HTTP/1.1\r\nContent-Length: 16777217\r\n\r\n")
        .await
        .unwrap();
    let (_finish, mut end) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move { raw_reply(&listener, false, b"", &mut end).await });
    let result = timeout(Duration::from_secs(1), server)
        .await
        .expect("still waiting for oversized body");
    let panic = result.unwrap_err().into_panic();
    assert_eq!(
        panic.downcast_ref::<&str>(),
        Some(&"request exceeds the transport limit")
    );
}
