/// How an allowed action of the doctor ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DoctorActionResult {
    Done(String),
    /// Done, and it lifted a ticket ceiling.
    BudgetRaised(String),
    /// Done, and it opened the pull request at `url`.
    Opened {
        url: String,
        detail: String,
    },
    Failed(String),
    /// Its precondition does not hold: nothing was changed.
    Refused(String),
}
