use serde::Deserialize;

/// The `severity` of an `error` event of the Gemini CLI; a warning does not stop the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeminiSeverity {
    Warning,
    Error,
}

impl GeminiSeverity {
    /// The wire value of this variant.
    pub const fn as_str(self) -> &'static str {
        match self {
            GeminiSeverity::Warning => "warning",
            GeminiSeverity::Error => "error",
        }
    }
}
