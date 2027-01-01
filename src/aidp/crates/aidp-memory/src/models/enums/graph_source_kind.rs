aidp_util::string_enum! {
    /// What a code graph was read from.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    pub enum GraphSourceKind {
        Scip = "scip",
        Graphify = "graphify",
    }
}
