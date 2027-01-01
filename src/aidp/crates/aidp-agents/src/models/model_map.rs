use super::model_map_option::ModelMapOption;

/// The delegation options of a provider and the name of the one a task that picks none runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelMap {
    pub options: Vec<ModelMapOption>,
    pub default_option: Option<String>,
}
