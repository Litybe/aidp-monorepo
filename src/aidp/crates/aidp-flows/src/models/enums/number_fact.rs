use crate::models::constants::policy::{
    FACT_PR_DIFF_LINES, FACT_PR_FILES_ADDED, FACT_PR_FILES_CHANGED, FACT_PR_FILES_REMOVED,
    FACT_RULE_FILES_ADDED, FACT_RULE_FILES_CHANGED, FACT_RULE_FILES_REMOVED,
};

/// A count a policy condition reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberFact {
    PrFilesChanged,
    PrFilesAdded,
    PrFilesRemoved,
    PrDiffLines,
    RuleFilesChanged,
    RuleFilesAdded,
    RuleFilesRemoved,
}

impl NumberFact {
    /// The count spelled `text`, if it names one.
    pub fn from_label(text: &str) -> Option<Self> {
        match text {
            FACT_PR_FILES_CHANGED => Some(Self::PrFilesChanged),
            FACT_PR_FILES_ADDED => Some(Self::PrFilesAdded),
            FACT_PR_FILES_REMOVED => Some(Self::PrFilesRemoved),
            FACT_PR_DIFF_LINES => Some(Self::PrDiffLines),
            FACT_RULE_FILES_CHANGED => Some(Self::RuleFilesChanged),
            FACT_RULE_FILES_ADDED => Some(Self::RuleFilesAdded),
            FACT_RULE_FILES_REMOVED => Some(Self::RuleFilesRemoved),
            _ => None,
        }
    }
}
