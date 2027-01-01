/// Why the release source has no release to offer.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error("no release was found yet")]
    NoRelease,
}
