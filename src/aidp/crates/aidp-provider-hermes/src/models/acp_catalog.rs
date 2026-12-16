/// The models and reasoning levels `hermes acp` offers in `session/new`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AcpCatalog {
    /// `(value, label)` of each model, in Hermes order.
    pub models: Vec<(String, String)>,
    pub efforts: Vec<String>,
    pub default_effort: Option<String>,
}
