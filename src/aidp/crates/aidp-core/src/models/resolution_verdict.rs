use crate::knowledge::Decision;
use std::path::PathBuf;

/// The decision for a run's feature note and the note it names.
pub(crate) struct ResolutionVerdict {
    pub(crate) decision: Decision,
    pub(crate) target: Option<PathBuf>,
    pub(crate) slug: Option<String>,
    /// Why a `superseded_by` chain leads nowhere.
    pub(crate) broken_pointer: Option<String>,
}
