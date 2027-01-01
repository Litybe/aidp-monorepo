/// Which command moves the checkout: each keeps its own noise and branch creation rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckoutRule {
    Ready,
    Sync,
}
