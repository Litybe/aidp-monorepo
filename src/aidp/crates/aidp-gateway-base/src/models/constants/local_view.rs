//! The local view URL, shared by the routes and the request log.

/// Path prefix of the view URLs; the segment after it is the view token.
pub const URL_PREFIX: &str = "/api/local-view/";
/// What the log writes in place of the view token.
pub const MASKED_TOKEN: &str = "***";
