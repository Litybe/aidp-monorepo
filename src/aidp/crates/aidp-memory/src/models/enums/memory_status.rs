aidp_util::string_enum! {
    /// Where a memory stands in its life cycle.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum MemoryStatus ("status", crate::error::MemoryError) {
        Proposed = "proposed",
        Active = "active",
        Stale = "stale",
        Archived = "archived",
        Superseded = "superseded",
    }
}
