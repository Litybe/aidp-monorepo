use serde::{Deserialize, Serialize};

/// Declared type of a pipeline input; an unknown one is kept and treated as a plain value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum InputKind {
    #[default]
    String,
    Bool,
    Enum,
    Int,
    List,
    Other(std::string::String),
}

impl InputKind {
    pub fn as_str(&self) -> &str {
        match self {
            InputKind::String => "string",
            InputKind::Bool => "bool",
            InputKind::Enum => "enum",
            InputKind::Int => "int",
            InputKind::List => "list",
            InputKind::Other(text) => text,
        }
    }
}

impl From<&str> for InputKind {
    fn from(text: &str) -> Self {
        match text {
            "string" => InputKind::String,
            "bool" => InputKind::Bool,
            "enum" => InputKind::Enum,
            "int" => InputKind::Int,
            "list" => InputKind::List,
            other => InputKind::Other(other.to_string()),
        }
    }
}

impl From<std::string::String> for InputKind {
    fn from(text: std::string::String) -> Self {
        Self::from(text.as_str())
    }
}

impl From<InputKind> for std::string::String {
    fn from(value: InputKind) -> Self {
        value.as_str().to_string()
    }
}

impl PartialEq<&str> for InputKind {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}
