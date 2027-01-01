use serde::{Deserialize, Serialize};

/// Whether a pipeline runs on its own or is only a brick for `uses:`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum PipelineKind {
    #[default]
    Pipeline,
    Fragment,
    Other(String),
}

impl PipelineKind {
    pub fn as_str(&self) -> &str {
        match self {
            PipelineKind::Pipeline => "pipeline",
            PipelineKind::Fragment => "fragment",
            PipelineKind::Other(text) => text,
        }
    }
}

impl From<&str> for PipelineKind {
    fn from(text: &str) -> Self {
        match text {
            "pipeline" => PipelineKind::Pipeline,
            "fragment" => PipelineKind::Fragment,
            other => PipelineKind::Other(other.to_string()),
        }
    }
}

impl From<String> for PipelineKind {
    fn from(text: String) -> Self {
        Self::from(text.as_str())
    }
}

impl From<PipelineKind> for String {
    fn from(value: PipelineKind) -> Self {
        value.as_str().to_string()
    }
}

impl PartialEq<&str> for PipelineKind {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}
