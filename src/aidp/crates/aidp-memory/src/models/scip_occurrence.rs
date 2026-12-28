/// A decoded SCIP `Occurrence`; line spans are 1-based and inclusive.
#[derive(Debug, Default)]
pub struct ScipOccurrence {
    pub symbol: String,
    pub definition: bool,
    pub lines: Option<(u32, u32)>,
    pub enclosing: Option<(u32, u32)>,
}
