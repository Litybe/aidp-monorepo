/// What a GitHub port without the operation answers.
#[derive(Debug, thiserror::Error)]
pub enum PortError {
    #[error("this GitHub port cannot {0}")]
    Unsupported(&'static str),
}
