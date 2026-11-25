//! Process-wide user settings: the defaults until a loaded `config.yaml` installs its own.

use crate::models::constants::settings_network::{SETTINGS_MAX_SECONDS, SETTINGS_MIN_VALUE};
use crate::models::system_settings::SystemSettings;
use std::sync::{Arc, LazyLock, RwLock};
use std::time::Duration;

static CURRENT: LazyLock<RwLock<Arc<SystemSettings>>> =
    LazyLock::new(|| RwLock::new(Arc::new(SystemSettings::default())));

/// The settings in force.
pub fn current() -> Arc<SystemSettings> {
    let guard = CURRENT
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    Arc::clone(&guard)
}

/// Makes `settings` the ones in force; nothing changes when they already are.
pub fn install(settings: SystemSettings) {
    let mut guard = CURRENT
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if **guard != settings {
        *guard = Arc::new(settings);
    }
}

pub(crate) fn seconds(value: u64) -> Duration {
    Duration::from_secs(value.clamp(SETTINGS_MIN_VALUE, SETTINGS_MAX_SECONDS))
}

const MAX_MILLIS: i64 = (SETTINGS_MAX_SECONDS * 1000) as i64;
const MAX_MINUTES: u64 = SETTINGS_MAX_SECONDS / 60;

/// A millisecond setting kept between 1 ms and [`SETTINGS_MAX_SECONDS`].
pub(crate) fn millis(value: i64) -> i64 {
    value.clamp(1, MAX_MILLIS)
}

/// A minute setting kept between 1 min and [`SETTINGS_MAX_SECONDS`].
pub(crate) fn minutes(value: u64) -> u64 {
    value.clamp(1, MAX_MINUTES)
}

pub(crate) fn ratio(value: f64) -> f64 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

pub(crate) fn trimmed_or<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        fallback
    } else {
        trimmed
    }
}

#[cfg(test)]
#[path = "../tests/unit/settings_tests.rs"]
mod tests;
