use thiserror::Error;

/// Why a policy file is refused. `at` names the place in the file (`rules[0].verdict`).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PolicyError {
    #[error("policy is not one readable YAML document: {0}")]
    Yaml(String),
    #[error("{at}: unknown key `{key}`")]
    UnknownKey { at: String, key: String },
    #[error("{at}: missing `{key}`")]
    Missing { at: String, key: String },
    #[error("{at}: {message}")]
    Invalid { at: String, message: String },
    #[error("condition `{text}`: {message}")]
    Condition { text: String, message: String },
}
