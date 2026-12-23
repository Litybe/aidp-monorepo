pub use crate::models::constants::http_status::STATUS_ACCEPTED;

/// Path segments of `POST /api/gateway/shutdown`.
pub const SEGMENT_GATEWAY: &str = "gateway";
pub const SEGMENT_SHUTDOWN: &str = "shutdown";
pub const NOT_LOOPBACK_MESSAGE: &str = "shutdown is accepted from the loopback address only";
