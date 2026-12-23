//! HTTP statuses the daemon answers with or reads.

pub const STATUS_OK: u16 = 200;
pub const STATUS_CREATED: u16 = 201;
pub const STATUS_ACCEPTED: u16 = 202;
pub const STATUS_NO_CONTENT: u16 = 204;
pub const STATUS_PARTIAL_CONTENT: u16 = 206;
pub const STATUS_BAD_REQUEST: u16 = 400;
pub const STATUS_UNAUTHORIZED: u16 = 401;
pub const STATUS_FORBIDDEN: u16 = 403;
pub const STATUS_NOT_FOUND: u16 = 404;
pub const STATUS_CONFLICT: u16 = 409;
pub const STATUS_TOO_LARGE: u16 = 413;
pub const STATUS_UNSUPPORTED: u16 = 415;
pub const STATUS_RANGE_NOT_SATISFIABLE: u16 = 416;
pub const STATUS_LOCKED: u16 = 423;
pub const STATUS_INTERNAL: u16 = 500;
pub const STATUS_BAD_GATEWAY: u16 = 502;
pub const STATUS_UNAVAILABLE: u16 = 503;
pub const STATUS_GATEWAY_TIMEOUT: u16 = 504;
