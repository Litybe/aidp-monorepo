/// What the store must do after a stage transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageMachineEffect {
    /// The reply was accepted: record the Pixellab usage of the run.
    RecordUsage,
    /// The interrupted row goes back to pending and runs again once.
    RunAgain,
}
