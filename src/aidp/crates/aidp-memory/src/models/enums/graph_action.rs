aidp_util::string_enum! {
    /// A structural question asked to the code graph.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum GraphAction ("graph action", crate::error::MemoryError) {
        Callers = "callers",
        Callees = "callees",
        Impact = "impact",
        Path = "path",
        Symbol = "symbol",
    }
}
