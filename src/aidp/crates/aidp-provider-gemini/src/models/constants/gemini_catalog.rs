//! The models the Gemini CLI offers: the built-in list, and the flag that asks the CLI for its own.

use std::time::Duration;

/// Models of `gemini --list-models` on a Google login; the CLI takes no effort.
pub const BUILT_IN_MODELS: [&str; 4] = [
    "auto",
    "gemini-2.5-pro",
    "gemini-3.5-flash",
    "gemini-3.1-flash-lite",
];
pub const LIST_MODELS_FLAG: &str = "--list-models";
/// How long the listing may take before it is given up and the built-in list kept.
pub const LIST_MODELS_TIMEOUT: Duration = Duration::from_secs(30);
/// The line a model entry of the listing opens with ends with its label in parentheses.
pub const LABEL_OPEN: &str = " (";
pub const LABEL_CLOSE: char = ')';
