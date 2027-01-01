/// The launch that asks for a workspace lane.
#[derive(Debug, Clone, Copy)]
pub struct LaneRequest<'a> {
    pub workspace_key: &'a str,
    pub read_only: bool,
    pub shared_writer_group: Option<&'a str>,
}
