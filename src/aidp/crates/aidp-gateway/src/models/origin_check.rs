/// The request's `Origin` header (empty when absent) and the allowlist it is checked against.
#[derive(Clone, Copy)]
pub(crate) struct OriginCheck<'a> {
    pub(crate) origin: &'a str,
    pub(crate) allowed: &'a [String],
}

impl OriginCheck<'_> {
    pub(crate) fn is_allowed(&self) -> bool {
        !self.origin.is_empty() && self.allowed.iter().any(|o| o == self.origin)
    }
}
