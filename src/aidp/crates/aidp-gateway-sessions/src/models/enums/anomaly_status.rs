aidp_util::string_enum! {
    /// Whether an anomaly report had enough tickets to score them.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    pub enum AnomalyStatus {
        Scored = "ok",
        InsufficientData = "insufficient_data",
    }
}
