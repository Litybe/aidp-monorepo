//! Durations and output keys of the PR wait probes.

pub const REVIEWS_QUIET_MS: i64 = 10 * 60 * 1000;

pub const OUTPUT_CONCLUSION: &str = "conclusion";
pub const OUTPUT_THREADS: &str = "threads";
pub const OUTPUT_NEW_THREADS: &str = "new_threads";
pub const OUTPUT_APPROVED: &str = "approved";

pub const OUTPUT_CLEAN: &str = "clean";

pub const CHECKS_NONE_GRACE_MS: i64 = 2 * 60 * 1000;
pub const WITH_HEAD_SHA: &str = "head_sha";
pub const OUTPUT_PASSED: &str = "passed";
pub const OUTPUT_FAILING: &str = "failing";
pub const OUTPUT_HEAD_SHA: &str = aidp_flows::models::constants::merge::OUTPUT_HEAD_SHA;
pub const OUTPUT_PENDING: &str = "pending";
