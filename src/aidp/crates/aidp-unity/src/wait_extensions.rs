//! The longer compile gate wait the doctor may grant one flow run.

use aidp_core::sync::lock;
use std::collections::HashMap;
use std::sync::Mutex;

/// Multiplier of the compile gate wait, by flow key; a flow without an entry waits the default.
#[derive(Default)]
pub struct UnityWaitExtensions {
    multipliers: Mutex<HashMap<String, u32>>,
}

impl UnityWaitExtensions {
    /// Grants flow `key` a wait `multiplier` times longer for its next compile gates.
    pub fn extend(&self, key: &str, multiplier: u32) {
        lock(&self.multipliers).insert(key.to_string(), multiplier.max(1));
    }

    /// The multiplier of flow `key`, 1 when none was granted.
    pub fn multiplier(&self, key: &str) -> u32 {
        lock(&self.multipliers).get(key).copied().unwrap_or(1)
    }
}

#[cfg(test)]
#[path = "../tests/unit/wait_extensions_tests.rs"]
mod tests;
