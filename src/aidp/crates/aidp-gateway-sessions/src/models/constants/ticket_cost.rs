//! Names and limits of the per-ticket cost report.

pub use aidp_util::names::PIPELINES_DIR;

/// Bucket key of a record the grouping cannot place.
pub const UNKNOWN_KEY: &str = "unknown";
/// Bucket key of the total row.
pub const TOTAL_KEY: &str = "total";
/// Footer label, unit words and separators (French, as the reports are).
pub const FOOTER_PREFIX: &str = "Coût : ";
pub const FOOTER_UNIT_MILLION: &str = " M";
pub const FOOTER_UNIT_THOUSAND: &str = " k";
pub const FOOTER_WINDOW_SUFFIX: &str = " % de la fenêtre 5 h";
