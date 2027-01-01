/// Whether a run outcome is delivered.
#[derive(Debug, PartialEq, Eq)]
pub enum DeliveryDecision<'a> {
    /// Posted to this webhook URL.
    Send(&'a str),
    /// Not sent, and why.
    Skip(String),
}
