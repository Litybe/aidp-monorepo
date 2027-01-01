/// Who has the main checkout of a project run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckoutState {
    /// On the branch of the ticket.
    Held,
    /// Given back by `git.restore`.
    Released,
}
