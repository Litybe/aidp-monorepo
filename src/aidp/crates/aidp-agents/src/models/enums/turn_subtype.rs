aidp_util::string_enum! {
    /// Subtypes of [`AgentEvent`](super::agent_event::AgentEvent) the host reads; a provider may send others.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    pub enum TurnSubtype {
        Init = "init",
        Success = "success",
        Error = "error",
        Interrupted = "interrupted",
    }
}
