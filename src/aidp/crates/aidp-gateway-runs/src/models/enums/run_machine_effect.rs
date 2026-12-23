/// What the store must do after a run transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunMachineEffect {
    /// The run reached a final status: record its Pixellab usage and refresh the knowledge notes.
    RecordEnded,
}
