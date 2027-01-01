use crate::knowledge::{Candidate, FeatureNote};

/// Every note scored against a run's queries.
pub(crate) struct NoteRanking<'a> {
    pub(crate) candidates: Vec<Candidate>,
    /// Best match before the supersede penalty.
    pub(crate) raw_top: Option<&'a FeatureNote>,
    pub(crate) raw_top_score: f32,
    pub(crate) raw_top_how: String,
}
