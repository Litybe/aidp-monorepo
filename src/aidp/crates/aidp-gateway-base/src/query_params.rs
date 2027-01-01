//! Typed reads of a request's query parameters, one convention for every route.

use aidp_util::env::is_enabled;
use std::collections::HashMap;

/// A boolean parameter: on with `1`, `true`, `yes` or `on`, off with `0` or `false`, else `default`.
pub fn flag_param(q: &HashMap<String, String>, key: &str, default: bool) -> bool {
    match q.get(key) {
        Some(value) if is_enabled(value) => true,
        Some(value) if value == "0" || value.eq_ignore_ascii_case("false") => false,
        _ => default,
    }
}

/// A numeric parameter, else `default`.
pub fn number_param(q: &HashMap<String, String>, key: &str, default: usize) -> usize {
    q.get(key)
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

#[cfg(test)]
#[path = "../tests/unit/query_params_tests.rs"]
mod tests;
