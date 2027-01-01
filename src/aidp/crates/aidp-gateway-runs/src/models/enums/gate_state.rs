/// Where a run stands at the gate of a stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateState {
    /// The stage has no gate.
    Ungated,
    /// The gate is not approved yet.
    Pending,
    Approved,
}
