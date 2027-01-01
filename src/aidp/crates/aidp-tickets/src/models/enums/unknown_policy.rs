aidp_util::string_enum! {
    /// What the budget guard does with no usage data; a word it does not know means `Conservative`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    pub enum UnknownPolicy {
        Conservative = "conservative",
        Allow = "allow",
        Block = "block",
    }
}
