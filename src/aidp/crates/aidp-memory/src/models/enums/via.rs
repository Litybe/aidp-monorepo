aidp_util::string_enum! {
    /// What found a search hit.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    pub enum Via {
        Bm25 = "bm25",
        Graph = "graph",
        Vector = "vector",
        Hybrid = "hybrid",
    }
}
