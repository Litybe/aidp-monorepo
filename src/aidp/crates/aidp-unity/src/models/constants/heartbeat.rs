//! Freshness of the editor heartbeat, one threshold for every reader.

/// A heartbeat older than this means the editor's main thread is stuck. The reimport of a branch
/// silences the heartbeat too: 135 s observed on PixelHood, so this leaves it a wide margin.
pub const HEARTBEAT_STALE_SECONDS: i64 = 300;
