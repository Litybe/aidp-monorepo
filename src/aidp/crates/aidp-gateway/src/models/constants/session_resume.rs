//! Refusals of a session resume.

pub const RESUME_PROVIDER_MISMATCH: &str = "cannot resume a session with a different provider";
pub const RESUME_MISSING: &str = "cannot resume: unknown session or missing provider session id";
pub const RESUME_UNSUPPORTED: &str =
    "cannot resume: the provider does not support resuming a session";
pub const RESUME_WORKSPACE_GONE: &str = "cannot resume: the workspace of the session is gone";
