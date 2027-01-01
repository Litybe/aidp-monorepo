aidp_util::string_enum! {
    /// What a memory reference points at.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum RefType ("reference type", crate::error::MemoryError) {
        Issue = "issue",
        Pr = "pr",
        Run = "run",
        Session = "session",
    }
}
