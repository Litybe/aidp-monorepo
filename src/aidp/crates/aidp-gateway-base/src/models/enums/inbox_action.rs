aidp_util::string_enum! {
    /// Inbox action offered on an entry.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    pub enum InboxAction {
        Decide = "decide",
        Open = "open",
        /// Answer the question of an agent session.
        Reply = "reply",
        /// Acknowledge the entry without acting on it.
        Dismiss = "dismiss",
    }
}
