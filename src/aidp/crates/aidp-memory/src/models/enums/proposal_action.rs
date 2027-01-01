aidp_util::string_enum! {
    /// What a knowledge proposal does to the notes.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum ProposalAction ("proposal action", crate::error::MemoryError) {
        Add = "add",
        Update = "update",
        Supersede = "supersede",
    }
}
