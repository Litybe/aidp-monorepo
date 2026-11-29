/// A program and arguments whose exit status and output tell whether the provider is logged in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeCommand {
    pub program: String,
    pub args: Vec<String>,
}
