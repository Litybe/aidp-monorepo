use thiserror::Error;

/// Why a policy file is refused. `at` names the place in the file (`rules[0].verdict`).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PolicyError {
    /// `line` and `column` count from 1; absent when the parser gives no position.
    #[error("policy is not one readable YAML document: {message}")]
    Yaml {
        message: String,
        line: Option<usize>,
        column: Option<usize>,
    },
    #[error("{at}: unknown key `{key}`")]
    UnknownKey { at: String, key: String },
    #[error("{at}: missing `{key}`")]
    Missing { at: String, key: String },
    #[error("{at}: {message}")]
    Invalid { at: String, message: String },
    #[error("condition `{text}`: {message}")]
    Condition { text: String, message: String },
}
