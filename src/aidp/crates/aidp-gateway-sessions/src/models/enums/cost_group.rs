aidp_util::string_enum! {
    /// The `groupBy` values of the ticket-aware usage report.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    pub enum CostGroup {
        Ticket = "ticket",
        Model = "model",
        Stage = "stage",
        Route = "route",
    }
}
