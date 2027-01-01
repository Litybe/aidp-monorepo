//! The global switch that stops every outbound GitHub call.

pub const OFFLINE_ENV: &str = aidp_util::env::OFFLINE_ENV;
pub const REFUSAL: &str = "AIDP_OFFLINE is set: no GitHub call is made";
pub const ANNOUNCEMENT: &str =
    "AIDP_OFFLINE is set: GitHub sync, label write-back, comments and PR actions are disabled";
pub const NETWORK_GIT_VERBS: [&str; 3] = ["push", "fetch", "pull"];
pub const GIT_OPTIONS_WITH_VALUE: [&str; 5] =
    ["-C", "-c", "--git-dir", "--work-tree", "--namespace"];
