use serde::Serialize;

/// What `route --from-unrouted` reports.
#[derive(Serialize)]
pub(crate) struct RouteBatchReply {
    pub routed: usize,
    pub left: usize,
    pub keys: Vec<String>,
    pub errors: Vec<String>,
}
