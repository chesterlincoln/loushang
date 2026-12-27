use super::*;
use std::{
    io::ErrorKind::{BrokenPipe, ConnectionReset, TimedOut},
    pin::Pin,
    task::{Context, Poll},
};

// Independently control the first and second write. A real TCP reset can
// surface at either stage, depending on buffering and scheduling.
struct FailWrite {
    allow_header: bool,
    error: io::ErrorKind,
    failed: bool,
}

impl tokio::io::AsyncWrite for FailWrite {
    fn poll_write(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        assert!(!self.failed, "continued after a write failure");
        if self.allow_header {
            assert!(bytes.ends_with(b"\r\n\r\n"));
            self.allow_header = false;
            return Poll::Ready(Ok(bytes.len()));
        }
        self.failed = true;
        Poll::Ready(Err(self.error.into()))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.poll_flush(cx)
    }
}

#[tokio::test]
async fn only_body_disconnects_tolerate_a_failed_write() {
    for (allow_header, error, expected) in [
        (false, BrokenPipe, Err(BrokenPipe)),
        (false, ConnectionReset, Err(ConnectionReset)),
        (true, BrokenPipe, Ok(())),
        (true, ConnectionReset, Ok(())),
        (true, TimedOut, Err(TimedOut)),
    ] {
        let mut writer = FailWrite {
            allow_header,
            error,
            failed: false,
        };
        let result = write_response(&mut writer, "200 OK", "two chunks").await;
        assert!(writer.failed);
        assert_eq!(result.map_err(|e| e.kind()), expected);
    }
}

#[test]
fn cancellation_accepts_only_eof_or_reset() {
    disconnect(Ok(0)).unwrap();
    disconnect(Err(ConnectionReset.into())).unwrap();
    assert_eq!(
        disconnect(Err(TimedOut.into())).unwrap_err().kind(),
        TimedOut
    );
    assert_eq!(
        disconnect(Ok(1)).unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
}

#[tokio::test]
async fn reset_after_first_event_releases_preview() {
    let local = Listener::bind("127.0.0.1:0").await.unwrap();
    let socket = tokio::net::TcpSocket::new_v4().unwrap();
    socket.set_zero_linger().unwrap();
    let mut client = socket.connect(local.local_addr().unwrap()).await.unwrap();
    let cancel = async {
        client
            .write_all(b"POST / HTTP/1.1\r\nContent-Length: 0\r\n\r\n")
            .await
            .unwrap();
        let event = first_event(Chat);
        let mut bytes = vec![0; event.len()];
        client.read_exact(&mut bytes).await.unwrap();
        assert_eq!(bytes, event.as_bytes());
        drop(client);
    };
    tokio::join!(cancel, wait_for_disconnect(local, Chat));
}

#[tokio::test]
async fn missing_or_repeated_length_cannot_yield_a_request() {
    for fields in [
        "Content-Length: 0\r\ncontent-length: 0\r\n",
        "Content-Length: 0\r\nCONTENT-LENGTH: 9\r\n",
        "content-length: 0\r\nContent-Length:1\r\n",
        "Content-Length: invalid\r\n",
        "",
    ] {
        let request = format!("POST / HTTP/1.1\r\n{fields}\r\n");
        assert_rejected(request.as_bytes(), false, io::ErrorKind::InvalidData).await;
    }
}
