use super::enums::provider_origin::ProviderOrigin;

/// The provider chosen for a stage, where the choice came from, and its concrete model, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub provider: String,
    pub origin: ProviderOrigin,
    pub model: Option<String>,
}
