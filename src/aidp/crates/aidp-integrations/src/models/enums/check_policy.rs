/// Whether a merge may go on when only the checks close the gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckPolicy {
    Require,
    Ignore,
}
