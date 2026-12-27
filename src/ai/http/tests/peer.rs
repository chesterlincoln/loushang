//! Private wire fixture. One deadline covers the whole exchange, including accept.
use super::{Anthropic, Chat, Protocol, Responses, json};
use std::{io, net::TcpListener, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener as Listener, TcpStream},
    time::timeout,
};

mod faults;

pub(super) const WAIT: Duration = Duration::from_secs(3);

pub(super) fn serve_once(listener: TcpListener, status: &str, data: &str) -> (String, Vec<u8>) {
    listener.set_nonblocking(true).unwrap();
    tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            let local = Listener::from_std(listener).unwrap();
            serve(&local, status, data).await
        })
}

pub(super) async fn serve(listener: &Listener, status: &str, data: &str) -> (String, Vec<u8>) {
    timeout(WAIT, exchange(listener, status, data))
        .await
        .expect("loopback exchange timed out")
        .expect("loopback exchange failed")
}

async fn exchange(listener: &Listener, status: &str, data: &str) -> io::Result<(String, Vec<u8>)> {
    let (mut conn, _) = listener.accept().await?;
    let input = capture(&mut conn).await?;
    write_response(&mut conn, status, data).await?;
    Ok(input)
}

async fn write_response(
    conn: &mut (impl tokio::io::AsyncWrite + Unpin),
    status: &str,
    data: &str,
) -> io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
        data.len()
    );
    conn.write_all(head.as_bytes()).await?;
    for chunk in data
        .as_bytes()
        .chunks(if data.len() > 65536 { 65536 } else { 7 })
    {
        if let Err(error) = conn.write_all(chunk).await {
            // Some consumers reject a response before the body is complete.
            if matches!(
                error.kind(),
                io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
            ) {
                break;
            }
            return Err(error);
        }
    }
    Ok(())
}

fn request_length(headers: &str) -> io::Result<usize> {
    let mut lengths = headers
        .lines()
        .skip(1)
        .filter_map(|line| line.split_once(':'))
        .filter(|(name, _)| name.eq_ignore_ascii_case("content-length"));
    let (_, value) = lengths.next().ok_or(io::ErrorKind::InvalidData)?;
    if lengths.next().is_some() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    value
        .trim()
        .parse()
        .map_err(|_| io::ErrorKind::InvalidData.into())
}

pub(super) async fn capture(conn: &mut TcpStream) -> io::Result<(String, Vec<u8>)> {
    let mut request = Vec::new();
    while !request.ends_with(b"\r\n\r\n") {
        request.push(conn.read_u8().await?);
        assert!(request.len() < 32768);
    }
    let raw = String::from_utf8(request).map_err(|_| io::ErrorKind::InvalidData)?;
    let n = request_length(&raw)?;
    let headers = raw
        .lines()
        .map(|line| match line.split_once(": ") {
            Some((key, value)) => format!("{}: {value}", key.to_ascii_lowercase()),
            None => line.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(n <= 16 * 1024 * 1024, "request exceeds the transport limit");
    let mut body = vec![0; n];
    conn.read_exact(&mut body).await?;
    Ok((headers, body))
}

#[test]
fn no_connect() {
    let (adapter, handle) = super::server(&super::model(super::Chat), "200 OK", String::new());
    drop(adapter);
    assert_timeout(handle.join().unwrap_err());
}

fn assert_timeout(panic: Box<dyn std::any::Any + Send>) {
    let text = panic.downcast_ref::<String>().unwrap();
    assert!(text.contains("loopback exchange timed out"), "{text}");
}

pub(super) async fn wait_for_disconnect(listener: Listener, api: Protocol) {
    timeout(WAIT, preview(&listener, api))
        .await
        .expect("preview did not close")
        .unwrap();
}

fn first_event(api: Protocol) -> String {
    let start = match api {
        Chat => json!({"choices":[{"delta":{"content":"a"}}]}),
        Responses => json!({"type":"response.output_text.delta","delta":"a"}),
        Anthropic => {
            json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":"a"}})
        }
    };
    let mut wire =
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n"
            .to_owned();
    if api == Anthropic {
        wire.push_str("data: {\"type\":\"message_start\",\"message\":{}}\n\n");
    }
    format!("{wire}data: {start}\n\n")
}

async fn preview(listener: &Listener, api: Protocol) -> io::Result<()> {
    let (mut conn, _) = listener.accept().await?;
    capture(&mut conn).await?;
    conn.write_all(first_event(api).as_bytes()).await?;
    disconnect(conn.read(&mut [0]).await)
}

fn disconnect(result: io::Result<usize>) -> io::Result<()> {
    match result {
        Ok(0) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::ConnectionReset => Ok(()),
        Err(e) => Err(e),
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unexpected second request",
        )),
    }
}

async fn check_incomplete(fragment: &str) {
    let local = Listener::bind("127.0.0.1:0").await.unwrap();
    let mut client = TcpStream::connect(local.local_addr().unwrap())
        .await
        .unwrap();
    client.write_all(fragment.as_bytes()).await.unwrap();
    let peer = tokio::spawn(async move { serve(&local, "200 OK", "").await });
    let failure = timeout(WAIT * 2, peer)
        .await
        .unwrap()
        .unwrap_err()
        .into_panic();
    assert_timeout(failure);
    let mut byte = [0];
    assert_eq!(
        timeout(WAIT, client.read(&mut byte))
            .await
            .unwrap()
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn incomplete_input_never_yields_a_capture() {
    tokio::join!(
        check_incomplete("POST /"),
        check_incomplete("POST / HTTP/1.1\r\nContent-Length: 3\r\n\r\nxy")
    );
}

#[tokio::test]
async fn early_eof_is_not_a_complete_request() {
    for part in ["POST /", "POST / HTTP/1.1\r\nContent-Length: 3\r\n\r\nxy"] {
        assert_rejected(part.as_bytes(), true, io::ErrorKind::UnexpectedEof).await;
    }
}

async fn assert_rejected(request: &[u8], send_eof: bool, expected: io::ErrorKind) {
    let local = Listener::bind("127.0.0.1:0").await.unwrap();
    let mut client = TcpStream::connect(local.local_addr().unwrap())
        .await
        .unwrap();
    client.write_all(request).await.unwrap();
    if send_eof {
        client.shutdown().await.unwrap();
    }
    let err = timeout(WAIT, exchange(&local, "200 OK", ""))
        .await
        .unwrap()
        .unwrap_err();
    assert_eq!(err.kind(), expected);
    assert_eq!(
        timeout(WAIT, client.read(&mut [0])).await.unwrap().unwrap(),
        0
    );
}
