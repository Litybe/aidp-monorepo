/// The answer to one question an agent asked: the labels chosen and an optional note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentAnswer {
    /// Position of the answered question in the question list.
    pub index: usize,
    pub question: String,
    pub labels: Vec<String>,
    pub note: Option<String>,
}
