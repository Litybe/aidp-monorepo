/// How a pending clarify card is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingClarifyKind {
    /// A `clarify-*` permission request: reply with a selected option.
    Permission,
    /// An `elicitation/create` form: reply with an action and content.
    Elicitation,
}
