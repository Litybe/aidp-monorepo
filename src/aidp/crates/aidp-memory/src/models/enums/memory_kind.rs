aidp_util::string_enum! {
    /// What a memory records.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum MemoryKind ("kind", crate::error::MemoryError) {
        Decision = "decision",
        Convention = "convention",
        Lesson = "lesson",
        Gotcha = "gotcha",
        Preference = "preference",
        Fact = "fact",
        Incident = "incident",
    }
}
