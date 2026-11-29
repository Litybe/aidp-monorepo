//! Daemon session statuses, in one place.

pub const QUEUED: &str = "queued";
pub const STARTING: &str = "starting";
pub const RUNNING: &str = "running";
pub const WAITING_USER: &str = "waiting_user";
pub const CANCELLING: &str = "cancelling";
pub const DONE: &str = "done";
pub const FAILED: &str = "failed";
pub const CANCELLED: &str = "cancelled";
pub const ORPHANED: &str = "orphaned";

/// The agent process exists: launching, working, awaiting an answer or being cancelled.
pub fn is_live(status: &str) -> bool {
    matches!(status, STARTING | RUNNING | WAITING_USER | CANCELLING)
}

pub fn is_final(status: &str) -> bool {
    matches!(status, DONE | FAILED | CANCELLED | ORPHANED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_and_final_are_disjoint() {
        for s in [STARTING, RUNNING, WAITING_USER, CANCELLING] {
            assert!(is_live(s) && !is_final(s), "{s}");
        }
        for s in [DONE, FAILED, CANCELLED, ORPHANED] {
            assert!(!is_live(s) && is_final(s), "{s}");
        }
        assert!(!is_live(QUEUED) && !is_final(QUEUED));
    }
}
