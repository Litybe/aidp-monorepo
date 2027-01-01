/// A stored flow row that could not be read or decoded.
#[derive(Debug)]
pub struct FlowStoreError {
    key: String,
    cause: String,
}

impl FlowStoreError {
    pub(crate) fn new(key: &str, cause: &anyhow::Error) -> Self {
        FlowStoreError {
            key: key.to_string(),
            cause: format!("{cause:#}"),
        }
    }
}

impl std::fmt::Display for FlowStoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "flow row of `{}` unreadable: {}",
            self.key, self.cause
        )
    }
}

impl std::error::Error for FlowStoreError {}
