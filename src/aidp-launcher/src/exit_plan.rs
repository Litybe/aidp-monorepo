//! Decision logic of the "stop services on exit" close sequence. The window must not freeze
//! while the daemon shuts down (up to ~35 s): the close request is cancelled, the services
//! are stopped in parallel on a worker, and the window closes when all of them are done.

use crate::services::Kind;

/// Where the close sequence stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// No close requested yet.
    Idle,
    /// Services are being stopped; the window shows "arrêt en cours…".
    Stopping,
    /// Everything is stopped (or nothing to stop): the next close request goes through.
    Done,
}

/// What to do with a close request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Let the window close.
    Close,
    /// Cancel the close and stop these services in parallel.
    BeginStop(Vec<Kind>),
    /// Cancel the close: a stop is already running.
    Wait,
}

/// Decides on a close request. Only running services are stopped.
pub fn on_close_request(
    phase: Phase,
    stop_on_exit: bool,
    running: [bool; Kind::COUNT],
) -> Decision {
    match phase {
        Phase::Done => Decision::Close,
        Phase::Stopping => Decision::Wait,
        Phase::Idle => {
            let kinds: Vec<Kind> = Kind::ALL.into_iter().filter(|k| running[k.idx()]).collect();
            if stop_on_exit && !kinds.is_empty() {
                Decision::BeginStop(kinds)
            } else {
                Decision::Close
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_without_stop_on_exit_or_nothing_running() {
        assert_eq!(
            on_close_request(Phase::Idle, false, [true; 3]),
            Decision::Close
        );
        assert_eq!(
            on_close_request(Phase::Idle, true, [false; 3]),
            Decision::Close
        );
    }

    #[test]
    fn stop_on_exit_stops_only_running_services() {
        assert_eq!(
            on_close_request(Phase::Idle, true, [true, false, true]),
            Decision::BeginStop(vec![Kind::Daemon, Kind::Desk])
        );
    }

    #[test]
    fn second_request_waits_then_done_closes() {
        assert_eq!(
            on_close_request(Phase::Stopping, true, [true; 3]),
            Decision::Wait
        );
        assert_eq!(
            on_close_request(Phase::Done, true, [true; 3]),
            Decision::Close
        );
    }
}
