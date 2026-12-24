//! The segments of a request path, percent-decoded: a flow step id such as
//! `ci@dev/ci_watch` or a plan task row such as `implement#t1` travels encoded.

use aidp_util::url::decode_path;

const SEGMENT_SEPARATOR: char = '/';

/// The decoded segments of `path` (already stripped of its prefix and slashes).
pub fn split(path: &str) -> Vec<String> {
    path.split(SEGMENT_SEPARATOR).map(decode_path).collect()
}

#[cfg(test)]
#[path = "../tests/unit/path_segments_tests.rs"]
mod tests;
