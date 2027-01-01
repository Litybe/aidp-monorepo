aidp_util::string_enum! {
    /// A budget verdict as `dispatcher.json` and the API spell it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    pub enum VerdictKind {
        Allow = "allow",
        Conservative = "conservative",
        Wait = "wait",
        Paused = "paused",
    }
}
