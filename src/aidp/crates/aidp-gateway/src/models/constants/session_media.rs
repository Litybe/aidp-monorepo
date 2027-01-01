//! Limits, content types and headers of the session file route.

pub use crate::models::constants::http_status::{
    STATUS_PARTIAL_CONTENT, STATUS_RANGE_NOT_SATISFIABLE,
};

pub const MAX_MEDIA_BYTES: u64 = 100 * 1024 * 1024;
pub const ACCEPT_RANGES_BYTES: &str = "bytes";
pub const RANGE_UNIT_PREFIX: &str = "bytes=";
pub const RANGE_UNSATISFIED_PREFIX: &str = "bytes */";
pub const FALLBACK_FILE_NAME: &str = "download";
pub const REPLACEMENT_CHAR: char = '_';
pub const MEDIA_TYPES: &[(&str, &str)] = &[
    ("mp3", "audio/mpeg"),
    ("wav", "audio/wav"),
    ("ogg", "audio/ogg"),
    ("m4a", "audio/mp4"),
    ("flac", "audio/flac"),
    ("opus", "audio/opus"),
    ("aac", "audio/aac"),
    ("mp4", "video/mp4"),
    ("mov", "video/quicktime"),
    ("webm", "video/webm"),
    ("mkv", "video/x-matroska"),
];
