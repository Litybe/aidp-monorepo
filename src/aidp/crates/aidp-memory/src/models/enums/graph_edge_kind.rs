aidp_util::string_enum! {
    /// How a code symbol depends on another.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum GraphEdgeKind ("graph edge kind", crate::error::MemoryError) {
        Calls = "calls",
        References = "references",
        Implements = "implements",
        Inherits = "inherits",
        Defines = "defines",
    }
}
