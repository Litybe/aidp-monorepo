//! HTTP input hardening (LOC-25): end-to-end scenarios 5 to 11 of the ticket,
//! against a daemon really started through `serve_on` (the LOC-23 harness).
//!
//! Scenario numbering follows the ticket: 5 (body over the bound, 413, both
//! via `Read::take` and via `Content-Length`, plus the exact-limit body), 6/7/10
//! (a refused body is drained before the 413 or the 403), 8 (malformed
//! JSON is named), 9 (an empty body is unchanged), 11 (a non-ASCII request line
//! is closed by tiny_http). Scenarios 1 to 4 live in `http_contract.rs` and in
//! the unit tests of `src/http.rs`.
//!
//! The client for big bodies is a raw `TcpStream` streaming from ONE fixed 64 KiB buffer; a
//! daemon closing early shows up as a write error: it drains the whole body before replying.
//! Peak memory itself needs a daemon in a process of its own, so no test measures it.
//!
//! No test sets `AIDP_MAX_BODY_BYTES`: the environment is process-global and
//! the tests of a binary run in parallel threads, so the default
//! `MAX_BODY_BYTES` is the known limit.

use aidp_gateway::http::{serve_on, HttpConfig, ServeHandle, MAX_BODY_BYTES};
use aidp_gateway::models::constants::uploads::MAX_UPLOAD_BODY_BYTES;
use aidp_testkit::TempWorkspace;
use serde_json::Value;
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

// ─────────────────────────────────────────────────────────────────────────────
// Helpers
// ─────────────────────────────────────────────────────────────────────────────

/// Size of the single buffer every big body is streamed from.
const CHUNK: usize = 64 * 1024;
/// How long the daemon must stay silent while the end of a refused body is withheld.
const SILENCE: Duration = Duration::from_millis(300);
/// Announced length of a refused body: one byte above the largest route bound.
const REFUSED_LEN: u64 = MAX_UPLOAD_BODY_BYTES as u64 + 1;

/// In-process daemon on an ephemeral port, same pattern as `http_contract.rs`.
fn boot_server(read_only: bool) -> (ServeHandle, u16) {
    let workspace = Box::leak(Box::new(TempWorkspace::new("gw-hardening")));
    let state_dir = workspace.path().to_path_buf();
    // Prevents the AutomationEngine from seeding its defaults.
    fs::write(state_dir.join(".defaults-seeded"), "").expect("failed to write .defaults-seeded");

    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("failed to bind on port 0");
    let port = listener.local_addr().expect("no local_addr").port();

    let config = HttpConfig {
        state_dir,
        vault_root: PathBuf::new(),
        hook_token: "hook-secret".to_string(),
        ui_token: "ui-secret".to_string(),
        read_only,
        allowed_origins: vec![],
    };
    let handle = serve_on(listener, config).expect("serve_on failed");
    (handle, port)
}

fn make_url(port: u16, path: &str) -> String {
    format!("http://127.0.0.1:{}{}", port, path)
}

/// How the request body is framed on the wire.
enum Framing {
    Length(u64),
    Chunked,
}

fn connect(port: u16) -> TcpStream {
    let stream = TcpStream::connect(("127.0.0.1", port)).expect("connect to the daemon");
    stream
        .set_read_timeout(Some(Duration::from_secs(60)))
        .expect("set_read_timeout");
    stream
        .set_write_timeout(Some(Duration::from_secs(60)))
        .expect("set_write_timeout");
    stream
}

fn write_or_fail(stream: &mut TcpStream, bytes: &[u8]) {
    stream.write_all(bytes).unwrap_or_else(|e| {
        panic!(
            "write failed ({:?}: {e}): the daemon closed the connection before draining the \
             body, which LOC-25 rejects",
            e.kind()
        )
    });
}

fn write_head(stream: &mut TcpStream, method: &str, path: &str, framing: &Framing) {
    let framing_header = match framing {
        Framing::Length(n) => format!("Content-Length: {n}"),
        Framing::Chunked => "Transfer-Encoding: chunked".to_string(),
    };
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\n\
         {framing_header}\r\nConnection: close\r\n\r\n"
    );
    write_or_fail(stream, head.as_bytes());
}

/// Write `len` copies of `byte`, from one fixed buffer, as raw body bytes.
fn stream_fill(stream: &mut TcpStream, byte: u8, len: u64) {
    let buf = vec![byte; CHUNK];
    let mut left = len;
    while left > 0 {
        let n = left.min(CHUNK as u64) as usize;
        write_or_fail(stream, &buf[..n]);
        left -= n as u64;
    }
}

/// Write `len` copies of `byte` as a chunked body, terminator included.
fn stream_chunked(stream: &mut TcpStream, byte: u8, len: u64) {
    let buf = vec![byte; CHUNK];
    let mut left = len;
    while left > 0 {
        let n = left.min(CHUNK as u64) as usize;
        write_or_fail(stream, format!("{n:x}\r\n").as_bytes());
        write_or_fail(stream, &buf[..n]);
        write_or_fail(stream, b"\r\n");
        left -= n as u64;
    }
    write_or_fail(stream, b"0\r\n\r\n");
}

/// Status code and body of the whole response on `stream`.
fn raw_response(stream: &mut TcpStream) -> (u16, String) {
    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .expect("failed to read the daemon's response");
    let text = String::from_utf8(raw).expect("response is not UTF-8");
    let status_line = text.lines().next().unwrap_or_default();
    let status = status_line
        .split(' ')
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or_else(|| panic!("no status in response {text:?}"));
    let body = text
        .split_once("\r\n\r\n")
        .map(|(_, b)| b.to_string())
        .unwrap_or_default();
    (status, body)
}

/// `method path` with a body of `len` bytes of `byte`, then the response.
fn send_filled(
    port: u16,
    method: &str,
    path: &str,
    framing: Framing,
    byte: u8,
    len: u64,
) -> (u16, String) {
    let mut stream = connect(port);
    write_head(&mut stream, method, path, &framing);
    match framing {
        Framing::Length(_) => stream_fill(&mut stream, byte, len),
        Framing::Chunked => stream_chunked(&mut stream, byte, len),
    }
    raw_response(&mut stream)
}

/// `method path` refused with a body over the bound: its last chunk is withheld first, and no
/// answer may come before it, since replying over an unread body makes the daemon allocate it.
fn send_refused(port: u16, method: &str, path: &str) -> (u16, String) {
    let mut stream = connect(port);
    write_head(&mut stream, method, path, &Framing::Length(REFUSED_LEN));
    stream_fill(&mut stream, 0, REFUSED_LEN - CHUNK as u64);
    stream
        .set_read_timeout(Some(SILENCE))
        .expect("set_read_timeout");
    match stream.read(&mut [0u8; 1]) {
        Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
        early => panic!("answered before the body was drained: {early:?}"),
    }
    stream
        .set_read_timeout(Some(Duration::from_secs(60)))
        .expect("set_read_timeout");
    stream_fill(&mut stream, 0, CHUNK as u64);
    raw_response(&mut stream)
}

fn assert_json_error(status: u16, body: &str, expected_status: u16) {
    assert_eq!(status, expected_status, "unexpected status, body {body:?}");
    let v: Value = serde_json::from_str(body)
        .unwrap_or_else(|e| panic!("response body is not JSON ({e}): {body:?}"));
    assert!(
        v["error"].is_string(),
        "response has no string `error` key: {body:?}"
    );
}

fn assert_no_session(port: u16) {
    let resp = ureq::get(&make_url(port, "/api/sessions"))
        .call()
        .expect("GET /api/sessions failed");
    assert_eq!(resp.status(), 200);
    let sessions: Value = resp.into_json().expect("invalid JSON response");
    assert_eq!(
        sessions.as_array().map(Vec::len),
        Some(0),
        "no session may be created by a refused body: {sessions}"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Scenario 5: a body above the bound is refused with 413
// ─────────────────────────────────────────────────────────────────────────────

/// Chunked, no Content-Length: only the `Read::take` bound can catch it.
#[test]
fn scenario_5_body_over_limit_is_413_via_take() {
    let (handle, port) = boot_server(false);
    let (status, body) = send_filled(
        port,
        "POST",
        "/api/sessions",
        Framing::Chunked,
        b'a',
        REFUSED_LEN,
    );
    assert_json_error(status, &body, 413);
    assert_no_session(port);
    handle.stop();
}

/// Content-Length above the bound: refused on the header, before reading.
#[test]
fn scenario_5_body_over_limit_is_413_via_content_length() {
    let (handle, port) = boot_server(false);
    let len = REFUSED_LEN;
    let (status, body) = send_filled(
        port,
        "POST",
        "/api/sessions",
        Framing::Length(len),
        b'a',
        len,
    );
    assert_json_error(status, &body, 413);
    assert_no_session(port);
    handle.stop();
}

/// A valid body of exactly `MAX_BODY_BYTES` reaches the route: the bound is
/// `>`, not `>=`. The unknown project makes `SessionManager::start` answer
/// 404 without starting anything.
#[test]
fn scenario_5_body_at_limit_is_not_413() {
    let (handle, port) = boot_server(false);
    let prefix = br#"{"projectId":"no-such-project","prompt":""#;
    let suffix = br#""}"#;
    let fill = (MAX_BODY_BYTES - prefix.len() - suffix.len()) as u64;

    let mut stream = connect(port);
    write_head(
        &mut stream,
        "POST",
        "/api/sessions",
        &Framing::Length(MAX_BODY_BYTES as u64),
    );
    write_or_fail(&mut stream, prefix);
    stream_fill(&mut stream, b'a', fill);
    write_or_fail(&mut stream, suffix);
    let (status, body) = raw_response(&mut stream);

    assert_eq!(status, 404, "body {body:?}");
    assert_eq!(body, r#"{"code":"not_found","error":"project not found"}"#);
    assert_no_session(port);
    handle.stop();
}

// ─────────────────────────────────────────────────────────────────────────────
// Scenario 8: a malformed JSON body is named as such
// ─────────────────────────────────────────────────────────────────────────────
#[test]
fn scenario_8_invalid_json_is_named() {
    let (handle, port) = boot_server(false);
    {
        let resp = ureq::post(&make_url(port, "/api/sessions"))
            .set("Content-Type", "application/json")
            .send_string(r#"{"projectId":"abc","prompt":"hi"#)
            .unwrap_or_else(|e| e.into_response().unwrap());
        assert_eq!(resp.status(), 400);
        assert_eq!(
            resp.into_string().expect("response body"),
            r#"{"code":"bad_request","error":"invalid JSON body"}"#
        );
    }
    handle.stop();
}

// ─────────────────────────────────────────────────────────────────────────────
// Scenario 9: an empty body keeps today's answer
// ─────────────────────────────────────────────────────────────────────────────

/// FROZEN: an absent body is still `{}` and is refused because it names neither
/// a `projectId` nor a workspace path.
#[test]
fn scenario_9_empty_body_is_unchanged() {
    let (handle, port) = boot_server(false);
    {
        let resp = ureq::post(&make_url(port, "/api/sessions"))
            .send_string("")
            .unwrap_or_else(|e| e.into_response().unwrap());
        assert_eq!(resp.status(), 400);
        assert_eq!(
            resp.into_string().expect("response body"),
            r#"{"code":"bad_request","error":"projectId or a workspace path is required"}"#
        );
    }
    handle.stop();
}

// ─────────────────────────────────────────────────────────────────────────────
// Scenario 11: a non-ASCII request line is closed by tiny_http
// ─────────────────────────────────────────────────────────────────────────────

/// FROZEN: tiny_http (`client.rs:80-94`, `AsciiString::from_ascii`) rejects
/// the request line and closes the connection; `handle()` never runs. This is
/// dependency behaviour, only characterised here — the `urldecode` fix itself
/// is proven by the unit tests in `src/http.rs`.
#[test]
fn scenario_11_non_ascii_request_line_is_closed_by_tiny_http() {
    let (handle, port) = boot_server(false);
    {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("set_read_timeout");
        write_or_fail(
            &mut stream,
            "GET /api/gateway/status?x=%a\u{e9} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n".as_bytes(),
        );
        let mut buf = [0u8; 1024];
        match stream.read(&mut buf) {
            Ok(0) => {}
            Ok(n) => panic!(
                "expected no response byte, got {n}: {:?}",
                String::from_utf8_lossy(&buf[..n])
            ),
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::ConnectionReset
                        | ErrorKind::ConnectionAborted
                        | ErrorKind::UnexpectedEof
                ) => {}
            Err(e) => panic!(
                "expected the connection to be closed, got {:?}: {e}",
                e.kind()
            ),
        }
    }
    {
        let resp = ureq::get(&make_url(port, "/api/gateway/status"))
            .call()
            .expect("GET /api/gateway/status after the rejected line");
        assert_eq!(resp.status(), 200);
    }
    handle.stop();
}

// ─────────────────────────────────────────────────────────────────────────────
// Scenarios 6, 7, 10: a refused body is drained, never buffered by the reply
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn scenario_6_413_bounds_daemon_memory() {
    let (handle, port) = boot_server(false);
    let (status, body) = send_refused(port, "POST", "/api/sessions");
    assert_json_error(status, &body, 413);
    handle.stop();
}

#[test]
fn scenario_7_get_with_huge_content_length_is_413_and_bounded() {
    let (handle, port) = boot_server(false);
    let (status, body) = send_refused(port, "GET", "/api/gateway/status");
    assert_json_error(status, &body, 413);
    handle.stop();
}

#[test]
fn scenario_10_read_only_403_does_not_buffer() {
    let (handle, port) = boot_server(true);
    let (status, body) = send_refused(port, "POST", "/api/sessions");
    assert_eq!(status, 403, "body {body:?}");
    assert_eq!(
        body,
        r#"{"code":"forbidden","error":"read-only mode: set AIDP_READ_ONLY=0 to allow writes"}"#
    );
    handle.stop();
}
