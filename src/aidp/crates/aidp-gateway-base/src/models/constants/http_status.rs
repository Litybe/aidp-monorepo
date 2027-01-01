//! HTTP statuses the daemon answers with or reads.

use crate::models::enums::api_status::ApiStatus;

pub const STATUS_OK: u16 = 200;
pub const STATUS_CREATED: u16 = 201;
pub const STATUS_ACCEPTED: u16 = 202;
pub const STATUS_NO_CONTENT: u16 = 204;
pub const STATUS_PARTIAL_CONTENT: u16 = 206;
pub const STATUS_BAD_REQUEST: u16 = ApiStatus::BadRequest.status();
pub const STATUS_UNAUTHORIZED: u16 = ApiStatus::Unauthorized.status();
pub const STATUS_FORBIDDEN: u16 = ApiStatus::Forbidden.status();
pub const STATUS_NOT_FOUND: u16 = ApiStatus::NotFound.status();
pub const STATUS_CONFLICT: u16 = ApiStatus::Conflict.status();
pub const STATUS_TOO_LARGE: u16 = ApiStatus::PayloadTooLarge.status();
pub const STATUS_UNSUPPORTED: u16 = 415;
pub const STATUS_RANGE_NOT_SATISFIABLE: u16 = 416;
pub const STATUS_LOCKED: u16 = 423;
pub const STATUS_INTERNAL: u16 = ApiStatus::Internal.status();
pub const STATUS_BAD_GATEWAY: u16 = ApiStatus::Upstream.status();
pub const STATUS_UNAVAILABLE: u16 = ApiStatus::Config.status();
pub const STATUS_GATEWAY_TIMEOUT: u16 = 504;
