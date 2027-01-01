use serde::{Deserialize, Serialize};

/// Kind of a plan task, as a `plan_tasks:` stage claims it; an unknown one is kept for the
/// validator to name.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum TaskKind {
    #[default]
    Code,
    Tests,
    Docs,
    Infra,
    Chore,
    Other(String),
}

impl TaskKind {
    pub fn as_str(&self) -> &str {
        match self {
            TaskKind::Code => "code",
            TaskKind::Tests => "tests",
            TaskKind::Docs => "docs",
            TaskKind::Infra => "infra",
            TaskKind::Chore => "chore",
            TaskKind::Other(text) => text,
        }
    }
}

impl From<&str> for TaskKind {
    fn from(text: &str) -> Self {
        match text {
            "code" => TaskKind::Code,
            "tests" => TaskKind::Tests,
            "docs" => TaskKind::Docs,
            "infra" => TaskKind::Infra,
            "chore" => TaskKind::Chore,
            other => TaskKind::Other(other.to_string()),
        }
    }
}

impl From<String> for TaskKind {
    fn from(text: String) -> Self {
        Self::from(text.as_str())
    }
}

impl From<TaskKind> for String {
    fn from(kind: TaskKind) -> Self {
        kind.as_str().to_string()
    }
}

impl std::fmt::Display for TaskKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Prints as the quoted word, as the planner reads it in an error.
impl std::fmt::Debug for TaskKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.as_str(), f)
    }
}
