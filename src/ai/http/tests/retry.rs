use super::{Anthropic, Chat, Responses, model, peer};
use crate::ai::*;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{io::AsyncWriteExt, net::TcpListener, time::timeout};

#[derive(Default)]
struct Witness {
    ids: Mutex<Vec<String>>,
    attempts: Mutex<Vec<u16>>,
    confirmations: Mutex<Vec<(u16, Result<Stop, CallError>)>>,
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
}

async fn interrupted(
    api: Protocol,
    streaming: bool,
    response: &[u8],
) -> (usize, Vec<u16>, CallError) {
    timeout(
        Duration::from_secs(10),
        interrupt_and_count(api, streaming, response),
    )
    .await
    .expect("interruption scenario timed out")
}

async fn interrupt_and_count(
    api: Protocol,
    streaming: bool,
    response: &[u8],
) -> (usize, Vec<u16>, CallError) {
    let m = model(api);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut a = HttpAdapter::api_key(&m, "offline").unwrap();
    a.endpoint = format!("http://{}/fixture", listener.local_addr().unwrap());
    let witness = Arc::new(Witness::default());
    let mut opts = CallOptions::with_adapter(a);
    opts.recorder = Some(witness.clone());
    opts.max_attempts = 2;
    opts.timeout = Duration::from_secs(3);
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
    let attempts = witness.attempts.lock().unwrap().clone();
    assert_eq!(
        *witness.confirmations.lock().unwrap(),
        vec![(n as u16, Err(error.clone()))]
    );
    let ids = witness.ids.lock().unwrap();
    assert_eq!(ids.len(), n + 1);
    assert!(ids.iter().all(|id| !id.is_empty() && id == &ids[0]));
    (n, attempts, error)
}

#[tokio::test]
async fn no_replay_when_the_receiver_read_the_post_and_then_disappeared() {
    for api in [Chat, Responses, Anthropic] {
        for streaming in [false, true] {
            for response in [&b""[..], b"HTTP/1.1 200 OK\r\nContent-Length: 900\r\n\r\n{"] {
                assert_eq!(
                    interrupted(api, streaming, response).await,
                    (1, vec![1], CallError::OutcomeUnknown),
                    "{api} stream={streaming}"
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
            429 | 503 => (2, vec![1, 2], CallError::Unavailable),
            _ => (1, vec![1], CallError::OutcomeUnknown),
        };
        assert_eq!(
            interrupted(Chat, false, reply.as_bytes()).await,
            expected,
            "{status}"
        );
    }
}

#[tokio::test]
async fn refused_connection_is_distinct_from_a_lost_reply() {
    let m = model(Chat);
    // Reserve a port without listening. No other process can accept this request.
    let socket = tokio::net::TcpSocket::new_v4().unwrap();
    socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let mut adapter = HttpAdapter::api_key(&m, "offline").unwrap();
    adapter.endpoint = format!("http://{}/fixture", socket.local_addr().unwrap());
    let witness = Arc::new(Witness::default());
    let mut opts = CallOptions::with_adapter(adapter);
    opts.timeout = Duration::from_secs(3);
    opts.max_attempts = 2;
    opts.recorder = Some(witness.clone());
    assert_eq!(
        complete(&m, Context::user("hi"), opts).await,
        Err(CallError::Unavailable)
    );
    assert_eq!(*witness.attempts.lock().unwrap(), vec![1, 2]);
    assert_eq!(
        *witness.confirmations.lock().unwrap(),
        vec![(2, Err(CallError::Unavailable))]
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
        serde_json::from_slice::<serde_json::Value>(&body).unwrap()["stream"],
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
