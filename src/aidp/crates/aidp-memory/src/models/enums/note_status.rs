aidp_util::string_enum! {
    /// The lifecycle of a knowledge note.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum NoteStatus ("note status", crate::error::MemoryError) {
        Active = "active",
        Proposed = "proposed",
        Superseded = "superseded",
    }
}

impl NoteStatus {
    /// Whether a note in this state is indexed and retrieved.
    pub fn is_retrievable(self) -> bool {
        self == NoteStatus::Active
    }
}
