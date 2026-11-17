//! `aidp gateway stop` posts to `/api/gateway/shutdown` and prints the daemon's answer.

use crate::common::{aidp, workspace};
use std::io::{Read, Write};
use std::net::TcpListener;

const REQUEST_LINE: &str = "POST /api/gateway/shutdown ";
const ANSWER: &str = "HTTP/1.1 202 Accepted\r\nContent-Type: application/json\r\nContent-Length: 41\r\nConnection: close\r\n\r\n{\"stopping\":true,\"alreadyStopping\":false}";

#[test]
fn stop_posts_the_shutdown_route() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut buffer = [0u8; 2048];
        let read = stream.read(&mut buffer).expect("read");
        stream.write_all(ANSWER.as_bytes()).expect("write");
        String::from_utf8_lossy(&buffer[..read]).into_owned()
    });
    let ws = workspace();
    let output = aidp(&ws)
        .args([
            "gateway",
            "stop",
            "--url",
            &format!("http://127.0.0.1:{port}"),
        ])
        .output()
        .expect("gateway stop should execute");
    let request = server.join().expect("server thread");
    assert!(request.starts_with(REQUEST_LINE), "{request}");
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"stopping\""));
}
