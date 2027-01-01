aidp_util::string_enum! {
    /// Who started a running session, as far as the lane counts care.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    pub enum OriginKind {
        Dispatcher = "dispatcher",
        Flow = "flow",
    }
}
