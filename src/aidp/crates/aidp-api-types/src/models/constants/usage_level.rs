//! Thresholds of a usage level.

/// Used fraction from which a quota window is `warn`.
pub const WARN_USED_FRACTION: f64 = 0.65;
/// Used fraction from which a quota window is `critical`.
pub const CRITICAL_USED_FRACTION: f64 = 0.85;
