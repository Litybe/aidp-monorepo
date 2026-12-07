/// The model value to set in Hermes for a requested model, and what follows from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelResolution {
    /// The value of the `model` config option to set.
    pub value: String,
    /// The model name Hermes reports once it runs it.
    pub bare: String,
    /// The reasoning effort carried by the requested name's suffix.
    pub effort: Option<String>,
}
