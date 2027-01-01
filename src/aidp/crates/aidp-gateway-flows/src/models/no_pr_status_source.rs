use crate::models::PrStatusSource;
use aidp_integrations::pr::PrStatus;

/// A source that knows no PR.
pub struct NoPrStatusSource;

impl PrStatusSource for NoPrStatusSource {
    fn status(&self, _key: &str) -> Option<PrStatus> {
        None
    }
}
