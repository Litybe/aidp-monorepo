aidp_util::string_enum! {
    /// Whether a proposed note serves every game or one.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum ProposalScope ("proposal scope", crate::error::MemoryError) {
        Global = "global",
        Project = "project",
    }
}
