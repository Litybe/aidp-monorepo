/// Where a reader of a session's events stands: the absolute index of the next event, and the
/// byte offset of that event in the JSONL log when the last read came from the file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EventCursor {
    pub index: usize,
    pub offset: Option<u64>,
}
