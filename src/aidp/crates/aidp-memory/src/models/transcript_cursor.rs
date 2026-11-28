use super::session_journal::SessionJournal;
use serde::{Deserialize, Serialize};

/// How far a transcript was read, and the journal built from that part.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptCursor {
    /// Bytes of the transcript already consumed, always at a line end.
    pub offset: u64,
    /// Hash of the first bytes of the transcript, to notice a replaced file.
    pub head: String,
    pub journal: SessionJournal,
}
