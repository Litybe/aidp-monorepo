/// Tokens the context window holds after a message, with the model that produced it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextReading {
    pub tokens: u64,
    pub model: Option<String>,
}
