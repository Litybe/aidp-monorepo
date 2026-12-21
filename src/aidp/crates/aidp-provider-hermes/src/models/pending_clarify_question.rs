/// One question from a `clarify` tool call, awaiting its sequential elicitation requests.
#[derive(Debug, Clone)]
pub struct PendingClarifyQuestion {
    pub question: String,
    pub choices: Vec<String>,
    pub multi_select: bool,
}
