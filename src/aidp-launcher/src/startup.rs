//! End of a start operation. A spawned service is "starting" until: the desk is input-idle
//! (`WaitForInputIdle` on our handle), the daemon / web server answer one readiness request,
//! or the process handle signals an early exit; whichever comes first, bounded by `BOUND`.
//! The decision loop (`wait`) is pure and driven by a `Probe`, so it is tested with fakes;
//! only `real` touches the OS / network.

use crate::config::Config;
use crate::graceful;
use crate::process_handle::{IdleResult, ProcHandle, WaitResult};
use crate::services::Kind;
use aidp_daemon_client::{loopback_url, HEALTH_PATH};
use std::sync::Arc;
use std::time::Duration;

/// Longest a start operation keeps the log panel fed after the spawn.
pub const BOUND: Duration = Duration::from_secs(10);
/// Time between two readiness checks.
pub const STEP: Duration = Duration::from_millis(500);
/// Time given to one readiness request.
const REQUEST_TIMEOUT: Duration = Duration::from_millis(400);

/// How the wait ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// The service signalled that it is up.
    Ready,
    /// The process exited (the waiter thread reports it too).
    Exited,
    /// Neither happened within the bound.
    Bound,
}

/// What `wait` needs to observe.
pub trait Probe {
    /// One non-blocking readiness check.
    fn ready(&mut self) -> bool;
    /// Waits up to `d` for the process to exit; true when it did. This is also the pause
    /// between two checks.
    fn exited_within(&mut self, d: Duration) -> bool;
}

/// Checks readiness, then waits `step` on the process, until ready / exited / `bound`.
pub fn wait(p: &mut dyn Probe, bound: Duration, step: Duration) -> Ended {
    let mut elapsed = Duration::ZERO;
    loop {
        if p.ready() {
            return Ended::Ready;
        }
        if p.exited_within(step) {
            return Ended::Exited;
        }
        elapsed += step;
        if elapsed >= bound {
            return Ended::Bound;
        }
    }
}

/// `GET /api/health` on the daemon, always on loopback.
pub fn daemon_health_url(daemon_url: &str) -> Option<String> {
    graceful::port_of(daemon_url).map(|p| loopback_url(p, HEALTH_PATH))
}

/// One-shot GET: any HTTP answer means the server is listening.
fn answers(url: &str) -> bool {
    match ureq::get(url).timeout(REQUEST_TIMEOUT).call() {
        Ok(_) | Err(ureq::Error::Status(..)) => true,
        Err(_) => false,
    }
}

/// Probe of a real service: the desk through input idle, the others through one request.
struct Real {
    handle: Arc<ProcHandle>,
    desk: bool,
    url: Option<String>,
}

impl Probe for Real {
    fn ready(&mut self) -> bool {
        if self.desk {
            self.handle.wait_input_idle(Duration::ZERO) == IdleResult::Idle
        } else {
            self.url.as_deref().is_some_and(answers)
        }
    }

    fn exited_within(&mut self, d: Duration) -> bool {
        match self.handle.wait(Some(d)) {
            WaitResult::Exited => true,
            WaitResult::TimedOut => false,
            // The wait itself failed: keep the pace of the loop (no hot spin) and let the
            // bound end it. The waiter thread of `Services` reports the failure.
            WaitResult::Failed(_) => {
                std::thread::sleep(d);
                false
            }
        }
    }
}

/// Builds the probe of a freshly spawned service.
pub fn real(kind: Kind, handle: Arc<ProcHandle>, cfg: &Config) -> impl Probe {
    let url = match kind {
        Kind::Daemon => daemon_health_url(&cfg.daemon_url),
        Kind::Web => Some(cfg.web_url.clone()).filter(|u| !u.trim().is_empty()),
        Kind::Desk => None,
    };
    Real {
        handle,
        desk: kind == Kind::Desk,
        url,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fake: ready after `ready_at` checks, exits after `exit_at` waits (both optional).
    struct Fake {
        checks: u32,
        waits: u32,
        ready_at: Option<u32>,
        exit_at: Option<u32>,
    }

    impl Probe for Fake {
        fn ready(&mut self) -> bool {
            self.checks += 1;
            self.ready_at.is_some_and(|n| self.checks >= n)
        }
        fn exited_within(&mut self, _d: Duration) -> bool {
            self.waits += 1;
            self.exit_at.is_some_and(|n| self.waits >= n)
        }
    }

    fn fake(ready_at: Option<u32>, exit_at: Option<u32>) -> Fake {
        Fake {
            checks: 0,
            waits: 0,
            ready_at,
            exit_at,
        }
    }

    const STEP_: Duration = Duration::from_millis(500);

    #[test]
    fn ready_first_wins() {
        let mut f = fake(Some(3), Some(10));
        assert_eq!(wait(&mut f, BOUND, STEP_), Ended::Ready);
        assert_eq!(f.checks, 3);
    }

    #[test]
    fn input_idle_at_once() {
        let mut f = fake(Some(1), None);
        assert_eq!(wait(&mut f, BOUND, STEP_), Ended::Ready);
        assert_eq!(f.waits, 0);
    }

    #[test]
    fn early_exit_wins() {
        let mut f = fake(Some(10), Some(2));
        assert_eq!(wait(&mut f, BOUND, STEP_), Ended::Exited);
        assert_eq!(f.waits, 2);
    }

    #[test]
    fn bound_reached_when_nothing_happens() {
        let mut f = fake(None, None);
        assert_eq!(wait(&mut f, BOUND, STEP_), Ended::Bound);
        assert_eq!(f.waits, 20); // 10 s / 500 ms
    }

    #[test]
    fn health_url_is_loopback() {
        assert_eq!(
            daemon_health_url("http://192.168.1.5:3001/").as_deref(),
            Some("http://127.0.0.1:3001/api/health")
        );
        assert_eq!(daemon_health_url("http://host:port"), None);
    }
}
