//! A command under test never inherits an `AIDP_*` variable of the developer's machine.

use std::ffi::OsString;

/// Prefix of every variable aidp reads.
const AIDP_PREFIX: &str = "AIDP_";

/// Names of the `AIDP_*` variables of this process, those a child would inherit.
pub fn inherited_aidp_variables() -> Vec<OsString> {
    std::env::vars_os()
        .map(|(name, _)| name)
        .filter(|name| name.to_string_lossy().starts_with(AIDP_PREFIX))
        .collect()
}
