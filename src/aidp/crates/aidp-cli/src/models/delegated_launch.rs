/// The claude command line and environment of one delegated task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelegatedLaunch {
    pub arguments: Vec<String>,
    pub environment: Vec<(String, String)>,
}
