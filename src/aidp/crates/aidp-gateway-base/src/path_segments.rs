//! The segments of a request path, percent-decoded: a flow step id such as
//! `ci@dev/ci_watch` or a plan task row such as `implement#t1` travels encoded.

use crate::models::constants::static_ui::API_PREFIX;
use aidp_util::url::decode_path;

const SEGMENT_SEPARATOR: char = '/';
const PATH_SEPARATORS: [char; 2] = [SEGMENT_SEPARATOR, '\\'];
const CURRENT_DIR: &str = ".";
const PARENT_DIR: &str = "..";

/// The decoded segments of `path` (already stripped of its prefix and slashes).
pub fn split(path: &str) -> Vec<String> {
    path.split(SEGMENT_SEPARATOR).map(decode_path).collect()
}

/// A request path without the `/api` prefix and its surrounding slashes.
pub fn route_path(path: &str) -> &str {
    path.trim_start_matches(API_PREFIX)
        .trim_matches(SEGMENT_SEPARATOR)
}

/// The decoded segments of an `/api` request path, for every route module.
/// A segment that would decode into a path (`%2F`, `..`) stays as written.
pub fn api_segments(path: &str) -> Vec<String> {
    let route = route_path(path);
    if route.is_empty() {
        return Vec::new();
    }
    route.split(SEGMENT_SEPARATOR).map(decode_name).collect()
}

fn decode_name(raw: &str) -> String {
    let decoded = decode_path(raw);
    if decoded.contains(PATH_SEPARATORS) || decoded == CURRENT_DIR || decoded == PARENT_DIR {
        raw.to_string()
    } else {
        decoded
    }
}

#[cfg(test)]
#[path = "../tests/unit/path_segments_tests.rs"]
mod tests;
