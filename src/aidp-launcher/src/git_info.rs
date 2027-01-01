/// Snapshot of the repository state.
#[derive(Clone, Default)]
pub struct GitInfo {
    pub branch: String,
    pub head: String,
    pub dirty: bool,
    pub ahead: u32,
    pub behind: u32,
    pub error: Option<String>,
}
