use aidp_core::id::{is_run_id, RUN_ID_LEN};
use aidp_util::paths::to_forward_slashes;

/// Normalize command output to make it comparable to insta snapshots by replacing
/// workspace paths, run IDs, and backslashes with consistent tokens.
///
/// Applies substitutions in order:
/// 1. Replace workspace path (both `/` and `\` variants) with `<WS>`
/// 2. Replace run IDs (format: 8 digits - 6 digits - 4 hex digits, e.g. `20260917-121500-a3f1`) with `<RUN_ID>`
/// 3. Replace remaining `\` with `/`
pub fn normalize(input: &str, ws: &crate::temp_workspace::TempWorkspace) -> String {
    let mut result = String::with_capacity(input.len());
    let ws_path_str = ws.path().to_string_lossy();
    let ws_path_forward = to_forward_slashes(&ws_path_str);
    let ws_path_backslash = ws_path_str.replace('/', "\\");

    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        // Try to match workspace path (backslash version first, as it's more specific on Windows)
        if bytes[i..].starts_with(ws_path_backslash.as_bytes()) {
            result.push_str("<WS>");
            i += ws_path_backslash.len();
        } else if bytes[i..].starts_with(ws_path_forward.as_bytes()) {
            result.push_str("<WS>");
            i += ws_path_forward.len();
        } else if is_run_id_start(&bytes[i..]) {
            // Try to match a run ID pattern: YYYYMMDD-HHMMSS-XXXX (4 hex)
            if let Some(run_id_len) = try_match_run_id(&bytes[i..]) {
                result.push_str("<RUN_ID>");
                i += run_id_len;
            } else {
                // Decode a full UTF-8 character instead of a single byte
                if let Some(ch) = input[i..].chars().next() {
                    result.push(ch);
                    i += ch.len_utf8();
                } else {
                    i += 1;
                }
            }
        } else {
            // Decode a full UTF-8 character instead of a single byte
            if let Some(ch) = input[i..].chars().next() {
                result.push(ch);
                i += ch.len_utf8();
            } else {
                i += 1;
            }
        }
    }

    // Replace any remaining backslashes with forward slashes
    to_forward_slashes(&result)
}

/// Check if we might be at the start of a run ID (starts with 8 digits)
fn is_run_id_start(bytes: &[u8]) -> bool {
    bytes.len() >= 8 && bytes[0..8].iter().all(|b| b.is_ascii_digit())
}

/// Try to match and consume a run ID pattern from the current position.
/// Format: 8 digits - 6 digits - 4 hex digits (lowercase)
/// Example: 20260917-121500-a3f1
/// Returns Some(length) if matched, None otherwise.
fn try_match_run_id(bytes: &[u8]) -> Option<usize> {
    let candidate = std::str::from_utf8(bytes.get(..RUN_ID_LEN)?).ok()?;
    is_run_id(candidate).then_some(RUN_ID_LEN)
}

#[cfg(test)]
#[path = "../tests/unit/normalize_tests.rs"]
mod tests;
