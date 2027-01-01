//! Query keys, path segments and error messages of the HTTP API that several route modules share.

pub const QUERY_LIMIT: &str = "limit";
/// Also the `project` field of the request bodies.
pub const QUERY_PROJECT: &str = "project";
pub const QUERY_PROVIDER: &str = "provider";
pub const QUERY_SERVICE: &str = "service";
pub const QUERY_STATUS: &str = "status";

pub const CANCEL_VERB: &str = "cancel";
pub const FLOWS_SEGMENT: &str = "flows";
pub const PROVIDERS_SEGMENT: &str = "providers";
pub const RESULT_SEGMENT: &str = "result";
pub const RUNS_SEGMENT: &str = "runs";

pub const NO_FILE: &str = "file not found";
pub const NO_RUN: &str = "run not found";
pub const NO_VAULT_MESSAGE: &str = "no vault configured";
pub const PATH_REQUIRED_MESSAGE: &str = "path is required";
pub const PROJECT_NOT_FOUND: &str = "project not found";
pub const SESSION_NOT_FOUND: &str = "session not found";
pub const TOO_LARGE: &str = "file too large";
