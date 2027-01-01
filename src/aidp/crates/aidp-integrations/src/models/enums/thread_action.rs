/// What is done to a review thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadAction {
    Resolve,
    Reopen,
}

impl ThreadAction {
    /// The action the wire flag `unresolve` asks for.
    pub fn from_unresolve(unresolve: bool) -> Self {
        if unresolve {
            Self::Reopen
        } else {
            Self::Resolve
        }
    }
}
