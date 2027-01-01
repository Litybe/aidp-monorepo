//! Graceful stop of the daemon: `POST /api/gateway/shutdown`, then a wait on the process
//! handle, then `TerminateProcess` only as a last resort. The decision logic is pure.

use crate::process_handle::{ProcHandle, TerminateResult};
use crate::send_error::SendError;
use aidp_daemon_client::{loopback_url, SHUTDOWN_PATH, TOKEN_HEADER};
use std::time::Duration;

const DEFAULT_PORT: u16 = 80;
/// Time given to the shutdown request itself (connect plus answer).
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);
/// Time the daemon gets to stop its sessions, flows and threads after a `202`
/// (flow actions get 5 s each, sessions are cancelled in parallel).
pub const GRACE_TIMEOUT: Duration = Duration::from_secs(30);
/// Time given to the process to exit by itself when the request failed.
pub const FALLBACK_TIMEOUT: Duration = Duration::from_secs(2);

/// The shutdown request: URL and optional token header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShutdownRequest {
    pub url: String,
    pub token: Option<String>,
}

/// Port of a `http://host:port/...` URL (80 when absent), `None` when unusable.
pub fn port_of(url: &str) -> Option<u16> {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    match authority.rsplit_once(':') {
        Some((_, p)) => p.parse::<u16>().ok(),
        None if authority.is_empty() => None,
        None => Some(DEFAULT_PORT),
    }
}

/// Builds the request for the daemon at `daemon_url`, always on 127.0.0.1. The token is sent
/// only with LAN access and when it is not empty. `None` when the URL has no usable port.
pub fn build_request(
    daemon_url: &str,
    lan_access: bool,
    token: Option<&str>,
) -> Option<ShutdownRequest> {
    let port = port_of(daemon_url)?;
    let token = token
        .map(str::trim)
        .filter(|t| lan_access && !t.is_empty())
        .map(str::to_string);
    Some(ShutdownRequest {
        url: loopback_url(port, SHUTDOWN_PATH),
        token,
    })
}

/// Sends the request; any answer other than a success status is an error.
pub fn send(request: &ShutdownRequest) -> Result<u16, SendError> {
    let mut call = ureq::post(&request.url).timeout(REQUEST_TIMEOUT);
    if let Some(token) = &request.token {
        call = call.set(TOKEN_HEADER, token);
    }
    match call.send_string("") {
        Ok(response) => Ok(response.status()),
        Err(error) => Err(send_error(error)),
    }
}

fn send_error(error: ureq::Error) -> SendError {
    match error {
        ureq::Error::Status(code, _) => SendError::Status(code),
        error => SendError::Transport(Box::new(error)),
    }
}

/// What the stop needs from the process.
pub trait Stoppable {
    /// Waits up to `timeout`; true when the process exited.
    fn wait_exit(&self, timeout: Duration) -> bool;
    /// Hard kill.
    fn terminate(&self) -> TerminateResult;
}

impl Stoppable for ProcHandle {
    fn wait_exit(&self, timeout: Duration) -> bool {
        self.wait_timeout(Some(timeout))
    }

    fn terminate(&self) -> TerminateResult {
        self.terminate_group()
    }
}

/// How the stop ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The process exited after the request, within the grace time.
    Graceful { waited: Duration },
    /// The process was terminated (or `kill` says why not); `reason` says why it came to that.
    Forced {
        waited: Duration,
        reason: String,
        kill: TerminateResult,
    },
}

/// Runs the stop: `send` the request, wait through the handle, terminate as a last resort.
/// `clock` returns the time elapsed since the start of the stop.
pub fn stop_sequence<E: std::fmt::Display>(
    process: &dyn Stoppable,
    send: impl FnOnce() -> Result<u16, E>,
    clock: &dyn Fn() -> Duration,
) -> Outcome {
    let (wait, failure) = match send() {
        Ok(_) => (GRACE_TIMEOUT, None),
        Err(error) => (FALLBACK_TIMEOUT, Some(format!("requête refusée ({error})"))),
    };
    if process.wait_exit(wait) {
        return Outcome::Graceful { waited: clock() };
    }
    let kill = process.terminate();
    Outcome::Forced {
        kill,
        waited: clock(),
        reason: failure.unwrap_or_else(|| "délai dépassé".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[test]
    fn a_refused_shutdown_keeps_its_status() {
        let response = ureq::Response::new(403, "Forbidden", "").unwrap();
        let error = send_error(ureq::Error::Status(403, response));
        assert!(matches!(error, SendError::Status(403)));
        assert_eq!(error.to_string(), "HTTP 403");
    }

    /// Fake process: exits after `exits_after` of virtual time, records waits and kills.
    struct Fake {
        now: Cell<Duration>,
        exits_after: Option<Duration>,
        waits: RefCell<Vec<Duration>>,
        killed: Cell<bool>,
    }

    impl Fake {
        fn new(exits_after: Option<Duration>) -> Self {
            Self {
                now: Cell::new(Duration::ZERO),
                exits_after,
                waits: RefCell::new(Vec::new()),
                killed: Cell::new(false),
            }
        }
    }

    impl Stoppable for Fake {
        fn wait_exit(&self, timeout: Duration) -> bool {
            self.waits.borrow_mut().push(timeout);
            match self.exits_after {
                Some(after) if after <= timeout => {
                    self.now.set(self.now.get() + after);
                    true
                }
                _ => {
                    self.now.set(self.now.get() + timeout);
                    false
                }
            }
        }
        fn terminate(&self) -> TerminateResult {
            self.killed.set(true);
            TerminateResult::Done
        }
    }

    fn run(fake: &Fake, answer: Result<u16, String>) -> Outcome {
        stop_sequence(fake, || answer, &|| fake.now.get())
    }

    #[test]
    fn request_targets_loopback_with_the_port_of_the_daemon_url() {
        let request = build_request("http://192.168.1.5:3001/", false, None).unwrap();
        assert_eq!(request.url, "http://127.0.0.1:3001/api/gateway/shutdown");
        assert_eq!(request.token, None);
        let bare = build_request("localhost", false, None).unwrap();
        assert_eq!(bare.url, "http://127.0.0.1:80/api/gateway/shutdown");
    }

    #[test]
    fn request_carries_the_token_only_with_lan_access() {
        let with = build_request(
            "http://127.0.0.1:3001",
            true,
            Some(
                " abc
",
            ),
        )
        .unwrap();
        assert_eq!(with.token.as_deref(), Some("abc"));
        assert_eq!(
            build_request("http://127.0.0.1:3001", false, Some("abc"))
                .unwrap()
                .token,
            None
        );
        assert_eq!(
            build_request("http://127.0.0.1:3001", true, Some("  "))
                .unwrap()
                .token,
            None
        );
        assert_eq!(
            build_request("http://127.0.0.1:3001", true, None)
                .unwrap()
                .token,
            None
        );
    }

    #[test]
    fn request_needs_a_usable_url() {
        assert_eq!(build_request("", true, None), None);
        assert_eq!(build_request("http://host:port", true, None), None);
    }

    #[test]
    fn exit_within_the_grace_time_is_graceful_and_never_terminates() {
        let fake = Fake::new(Some(Duration::from_secs(4)));
        let outcome = run(&fake, Ok(202));
        assert_eq!(
            outcome,
            Outcome::Graceful {
                waited: Duration::from_secs(4)
            }
        );
        assert_eq!(*fake.waits.borrow(), vec![GRACE_TIMEOUT]);
        assert!(!fake.killed.get());
    }

    #[test]
    fn no_exit_within_the_grace_time_terminates() {
        let fake = Fake::new(None);
        let outcome = run(&fake, Ok(202));
        assert_eq!(
            outcome,
            Outcome::Forced {
                waited: GRACE_TIMEOUT,
                reason: "délai dépassé".into(),
                kill: TerminateResult::Done
            }
        );
        assert!(fake.killed.get());
    }

    #[test]
    fn failed_request_waits_briefly_then_terminates() {
        let fake = Fake::new(None);
        let outcome = run(&fake, Err("HTTP 403".into()));
        assert_eq!(
            outcome,
            Outcome::Forced {
                waited: FALLBACK_TIMEOUT,
                reason: "requête refusée (HTTP 403)".into(),
                kill: TerminateResult::Done
            }
        );
        assert_eq!(*fake.waits.borrow(), vec![FALLBACK_TIMEOUT]);
        assert!(fake.killed.get());
    }

    #[test]
    fn failed_request_but_process_already_gone_is_not_terminated() {
        let fake = Fake::new(Some(Duration::from_millis(100)));
        let outcome = run(&fake, Err("connection refused".into()));
        assert_eq!(
            outcome,
            Outcome::Graceful {
                waited: Duration::from_millis(100)
            }
        );
        assert!(!fake.killed.get());
    }
}
