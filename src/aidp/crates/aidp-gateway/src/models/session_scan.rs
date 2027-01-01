use aidp_api_types::SessionSearchHit;

/// What the search of one session found.
#[derive(Default)]
pub(crate) struct SessionScan {
    pub(crate) hits: Vec<SessionSearchHit>,
    pub(crate) hit_count: u32,
    pub(crate) message_count: u32,
    /// A scan limit cut the search short.
    pub(crate) truncated: bool,
}
