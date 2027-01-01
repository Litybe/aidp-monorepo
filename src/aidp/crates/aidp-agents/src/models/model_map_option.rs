/// A named delegation option of a provider: the model and effort it resolves to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelMapOption {
    pub name: String,
    pub model: Option<String>,
    pub effort: Option<String>,
}
