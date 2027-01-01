aidp_util::string_enum! {
    /// The `mode` the dispatcher reports and persists.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    pub enum DispatcherMode {
        Busy = "busy",
        NoVault = "no-vault",
        Paused = "paused",
        Waiting = "waiting",
        Normal = "normal",
    }
}
