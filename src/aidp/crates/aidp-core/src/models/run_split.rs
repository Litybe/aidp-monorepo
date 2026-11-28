/// A run row cut into its hot columns and its cold row.
#[derive(Debug, Clone)]
pub struct RunSplit {
    pub data: String,
    pub native: Option<String>,
    /// The request text of the given view, `null` when it holds none; `None` when no view is given.
    pub request: Option<String>,
    pub state: String,
}
