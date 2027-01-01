/// Why a request body was not taken.
#[derive(Debug, thiserror::Error)]
pub enum BodyError {
    #[error("the request body could not be read: {0}")]
    Read(#[from] std::io::Error),
    #[error("the request body stopped after {received} of {declared} bytes")]
    Truncated { declared: usize, received: usize },
    #[error("request body over the limit")]
    TooLarge,
}
