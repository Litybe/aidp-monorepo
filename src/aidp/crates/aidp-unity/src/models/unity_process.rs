/// A running Unity editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnityProcess {
    pub pid: u32,
    pub command_line: String,
}
