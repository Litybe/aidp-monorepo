aidp_util::string_enum! {
    /// The `groupBy` values [`crate::usage::aggregate`] serves.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    pub enum UsageGroup {
        Day = "day",
        Project = "project",
        Template = "template",
        Origin = "origin",
    }
}
