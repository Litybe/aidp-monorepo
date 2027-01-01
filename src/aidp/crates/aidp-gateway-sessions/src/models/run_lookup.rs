/// The session facts its run is searched with.
#[derive(Debug, Clone, Copy)]
pub struct RunLookup<'a> {
    pub session_id: &'a str,
    pub cwd: &'a str,
    pub started_at: &'a str,
    /// Run id captured on the session record.
    pub workflow_run_id: Option<&'a str>,
}
