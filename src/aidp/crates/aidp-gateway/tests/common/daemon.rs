//! A gateway served on a free loopback port for one test, stopped when dropped.

use super::config::config;
use aidp_gateway::http::{serve_on, ServeHandle};
use serde_json::Value;
use std::fs;
use std::net::TcpListener;
use std::path::Path;

const LOOPBACK: &str = "127.0.0.1";
const DEFAULTS_SEEDED_MARKER: &str = ".defaults-seeded";

pub struct TestDaemon {
    pub port: u16,
    handle: Option<ServeHandle>,
}

impl TestDaemon {
    /// Serves `vault` writable, with its state dir marked as already seeded with the defaults.
    pub fn boot(vault: &Path) -> Self {
        let state_dir = aidp_tickets::state_access::state_dir(vault).unwrap();
        fs::write(state_dir.join(DEFAULTS_SEEDED_MARKER), "").unwrap();
        let listener = TcpListener::bind((LOOPBACK, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let config = config(state_dir, vault.to_path_buf());
        Self {
            port,
            handle: Some(serve_on(listener, config).unwrap()),
        }
    }

    pub fn get(&self, path: &str) -> (u16, Value) {
        reply(ureq::get(&self.url(path)).call())
    }

    pub fn post(&self, path: &str, body: Value) -> (u16, Value) {
        reply(ureq::post(&self.url(path)).send_json(body))
    }

    pub fn put(&self, path: &str, body: Value) -> (u16, Value) {
        reply(ureq::put(&self.url(path)).send_json(body))
    }

    fn url(&self, path: &str) -> String {
        format!("http://{LOOPBACK}:{}{path}", self.port)
    }
}

impl Drop for TestDaemon {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            handle.stop();
        }
    }
}

/// The status and JSON body of a call, whether it succeeded or was refused.
pub fn reply(result: Result<ureq::Response, ureq::Error>) -> (u16, Value) {
    let response = match result {
        Ok(response) | Err(ureq::Error::Status(_, response)) => response,
        Err(error) => panic!("request failed: {error}"),
    };
    (
        response.status(),
        response.into_json().unwrap_or(Value::Null),
    )
}
