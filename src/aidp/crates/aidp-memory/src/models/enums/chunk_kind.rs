aidp_util::string_enum! {
    /// How a chunk was cut from its file.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    pub enum ChunkKind {
        Section = "section",
        Type = "type",
        Members = "members",
        Method = "method",
        Text = "text",
    }
}
