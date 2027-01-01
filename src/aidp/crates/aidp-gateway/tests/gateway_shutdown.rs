//! `POST /api/gateway/shutdown`: same stop channel as Ctrl-C, loopback only, token and
//! read-only rules of the other mutating routes.

use crate::common::config;
use aidp_gateway::app_state::shutdown_peer_allowed;
use aidp_gateway::http::ServeHandle;
use aidp_gateway::http::{serve_on, serve_on_authenticated, HttpConfig};
use aidp_testkit::temp_workspace::TempWorkspace;
use serde_json::Value;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

const TOKEN: &str = "ui-secret";
const TOKEN_HEADER: &str = "X-Aidp-Token";
const STOP_WAIT: Duration = Duration::from_secs(10);
const NO_STOP_WAIT: Duration = Duration::from_millis(300);

struct Daemon {
    handle: ServeHandle,
    base: String,
    port: u16,
}

fn boot(tag: &str, ui_token: &str, read_only: bool, authenticated: bool) -> Daemon {
    let workspace = Box::leak(Box::new(TempWorkspace::new(tag)));
    let state_dir: PathBuf = workspace.path().to_path_buf();
    std::fs::write(state_dir.join(".defaults-seeded"), "").expect("seed marker");
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let config = HttpConfig {
        hook_token: String::new(),
        ui_token: ui_token.to_string(),
        read_only,
        ..config::config(state_dir, PathBuf::new())
    };
    let handle = if authenticated {
        serve_on_authenticated(listener, config)
    } else {
        serve_on(listener, config)
    }
    .expect("serve");
    Daemon {
        handle,
        base: format!("http://127.0.0.1:{port}/api"),
        port,
    }
}

fn stops_accepting(port: u16) -> bool {
    let deadline = std::time::Instant::now() + STOP_WAIT;
    while std::time::Instant::now() < deadline {
        if TcpStream::connect(("127.0.0.1", port)).is_err() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

fn post(daemon: &Daemon, token: Option<&str>) -> ureq::Response {
    let mut request = ureq::post(&format!("{}/gateway/shutdown", daemon.base));
    if let Some(token) = token {
        request = request.set(TOKEN_HEADER, token);
    }
    request
        .send_string("")
        .unwrap_or_else(|error| error.into_response().expect("transport error"))
}

#[test]
fn route_answers_202_then_triggers_the_stop_and_the_listener_closes() {
    let daemon = boot("gs-1", "", false, false);
    let reply = post(&daemon, None);
    assert_eq!(reply.status(), 202);
    let body: Value = reply.into_json().expect("json");
    assert_eq!(body["stopping"], true);
    assert_eq!(body["alreadyStopping"], false);
    assert!(daemon.handle.wait_stop_request(STOP_WAIT));
    let port = daemon.port;
    daemon.handle.stop();
    assert!(stops_accepting(port));
}

#[test]
fn second_call_while_stopping_is_202_already_stopping() {
    let daemon = boot("gs-2", "", false, false);
    assert_eq!(post(&daemon, None).status(), 202);
    assert!(daemon.handle.wait_stop_request(STOP_WAIT));
    let second = post(&daemon, None);
    assert_eq!(second.status(), 202);
    let body: Value = second.into_json().expect("json");
    assert_eq!(body["alreadyStopping"], true);
    daemon.handle.stop();
}

#[test]
fn token_is_required_when_the_server_demands_it() {
    let daemon = boot("gs-3", TOKEN, false, true);
    assert_eq!(post(&daemon, None).status(), 401);
    assert_eq!(post(&daemon, Some("wrong")).status(), 401);
    assert!(!daemon.handle.wait_stop_request(NO_STOP_WAIT));
    assert_eq!(post(&daemon, Some(TOKEN)).status(), 202);
    assert!(daemon.handle.wait_stop_request(STOP_WAIT));
    daemon.handle.stop();
}

#[test]
fn read_only_mode_refuses_the_shutdown() {
    let daemon = boot("gs-4", "", true, false);
    assert_eq!(post(&daemon, None).status(), 403);
    assert!(!daemon.handle.wait_stop_request(NO_STOP_WAIT));
    daemon.handle.stop();
}

#[test]
fn only_loopback_peers_are_allowed() {
    assert!(shutdown_peer_allowed(Some(IpAddr::V4(Ipv4Addr::LOCALHOST))));
    assert!(shutdown_peer_allowed(Some(IpAddr::V6(Ipv6Addr::LOCALHOST))));
    assert!(!shutdown_peer_allowed(Some(IpAddr::V4(Ipv4Addr::new(
        192, 168, 1, 20
    )))));
    assert!(!shutdown_peer_allowed(Some(IpAddr::V6(
        Ipv6Addr::UNSPECIFIED
    ))));
    assert!(!shutdown_peer_allowed(None));
}
