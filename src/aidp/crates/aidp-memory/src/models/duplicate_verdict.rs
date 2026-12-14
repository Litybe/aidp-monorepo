use crate::models::constants::knowledge_proposals::{INBOX_COSINE, MERGE_COSINE};

/// How a proposed note relates to the notes already in the vault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DuplicateVerdict {
    /// The same note: only its evidence grows. Holds the vault-relative path.
    Same(String),
    /// Close to a note: a human decides. Holds the vault-relative path.
    Close(String),
    /// Nothing comparable.
    Fresh,
}

impl DuplicateVerdict {
    /// The verdict of a best cosine `score` against `target`.
    pub fn classify(score: f64, target: String) -> Self {
        if score >= MERGE_COSINE {
            Self::Same(target)
        } else if score >= INBOX_COSINE {
            Self::Close(target)
        } else {
            Self::Fresh
        }
    }
}
