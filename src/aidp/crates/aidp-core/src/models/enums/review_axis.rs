use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// What a review stage audits, read from its `inputs.axis`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum ReviewAxis {
        Correctness = "correctness",
        Security = "security",
        Performance = "performance",
        Maintainability = "maintainability",
        Synthesis = "synthesis",
    }
}

impl ReviewAxis {
    /// Whether this axis audits a diff itself rather than merging the other axes.
    pub const fn is_dimension(&self) -> bool {
        !matches!(self, Self::Synthesis)
    }
}
