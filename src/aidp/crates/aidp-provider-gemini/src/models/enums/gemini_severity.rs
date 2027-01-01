use serde::Deserialize;

aidp_util::string_enum! {
    /// The `severity` of an `error` event of the Gemini CLI; a warning does not stop the run.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
    pub enum GeminiSeverity {
        Warning = "warning",
        Error = "error",
    }
}
