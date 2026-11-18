//! A one-shot fake HTTP server that reads the whole request before answering and closes the
//! connection cleanly. Closing with unread request bytes makes Windows reset the connection
//! (os error 10054) before the client has read the answer.

use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::thread::JoinHandle;
use std::time::Duration;

const LOOPBACK: &str = "127.0.0.1";
const HEADER_END: &[u8] = b"\r\n\r\n";
const CONTENT_LENGTH: &str = "content-length:";
const READ_CHUNK: usize = 4096;
const DRAIN_TIMEOUT: Duration = Duration::from_secs(2);

/// The request a [`serve_once`] server received.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordedRequest {
    /// Request line and headers, without the blank line.
    pub head: String,
    /// The body, `Content-Length` bytes of it.
    pub body: String,
}

impl RecordedRequest {
    /// The request as sent: head, blank line, body.
    pub fn text(&self) -> String {
        format!("{}\r\n\r\n{}", self.head, self.body)
    }
}

fn header_end(received: &[u8]) -> Option<usize> {
    received
        .windows(HEADER_END.len())
        .position(|window| window == HEADER_END)
}

fn declared_length(head: &str) -> usize {
    head.lines()
        .find_map(|line| {
            let line = line.to_lowercase();
            line.strip_prefix(CONTENT_LENGTH)
                .and_then(|value| value.trim().parse::<usize>().ok())
        })
        .unwrap_or(0)
}

/// Reads one request completely: the headers, then `Content-Length` body bytes.
pub fn read_request(stream: &mut TcpStream) -> std::io::Result<RecordedRequest> {
    let mut received = Vec::new();
    let mut chunk = [0u8; READ_CHUNK];
    loop {
        if let Some(split) = header_end(&received) {
            let head = String::from_utf8_lossy(&received[..split]).into_owned();
            let wanted = split + HEADER_END.len() + declared_length(&head);
            if received.len() >= wanted {
                let body = String::from_utf8_lossy(&received[split + HEADER_END.len()..wanted])
                    .into_owned();
                return Ok(RecordedRequest { head, body });
            }
        }
        let count = stream.read(&mut chunk)?;
        if count == 0 {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        received.extend_from_slice(&chunk[..count]);
    }
}

/// Writes `response`, stops sending, then waits for the client to close so no reset follows.
pub fn respond_and_close(mut stream: TcpStream, response: &str) -> std::io::Result<()> {
    stream.write_all(response.as_bytes())?;
    stream.flush()?;
    stream.shutdown(Shutdown::Write)?;
    stream.set_read_timeout(Some(DRAIN_TIMEOUT))?;
    let mut sink = [0u8; READ_CHUNK];
    while matches!(stream.read(&mut sink), Ok(count) if count > 0) {}
    Ok(())
}

/// Starts a server answering one connection with `response` (a complete HTTP message). Returns
/// its base URL and the thread, which yields the request it received.
pub fn serve_once(response: String) -> (String, JoinHandle<RecordedRequest>) {
    let listener = TcpListener::bind((LOOPBACK, 0)).expect("bind the fake server");
    let url = format!("http://{}", listener.local_addr().expect("local address"));
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let request = read_request(&mut stream).unwrap_or_default();
        let _ = respond_and_close(stream, &response);
        request
    });
    (url, handle)
}

/// A complete JSON HTTP/1.1 response with the right `Content-Length`.
pub fn json_response(status: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_reads_headers_and_body_and_answers_a_slow_client() {
        let (url, handle) = serve_once(json_response("200 OK", "{}"));
        let address = url.trim_start_matches("http://").to_string();
        let mut client = TcpStream::connect(address).unwrap();
        client
            .write_all(b"POST /x HTTP/1.1\r\nContent-Length: 6\r\n\r\nabc")
            .unwrap();
        std::thread::sleep(Duration::from_millis(50));
        client.write_all(b"def").unwrap();
        let mut answer = String::new();
        client.read_to_string(&mut answer).unwrap();
        assert!(answer.ends_with("{}"), "{answer}");
        let request = handle.join().unwrap();
        assert!(request.head.starts_with("POST /x "), "{request:?}");
        assert_eq!(request.body, "abcdef");
    }
}
