/// A `FlowState` as stored: the hot object that changes with every step, and the frozen definition
/// (none when it is empty) and ticket snapshot that are written once.
pub struct FlowSplitState {
    pub hot: String,
    pub def: Option<String>,
    pub ticket: String,
}
