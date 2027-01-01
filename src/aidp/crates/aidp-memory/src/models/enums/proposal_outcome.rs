aidp_util::string_enum! {
    /// What ingestion did with one knowledge proposal.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum ProposalOutcome ("proposal outcome", crate::error::MemoryError) {
        Added = "added",
        Merged = "merged",
        Inboxed = "inboxed",
        Updated = "updated",
        Superseded = "superseded",
    }
}
