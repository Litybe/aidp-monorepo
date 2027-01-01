use serde::Serialize;

/// Body of one profiler reading.
#[derive(Serialize)]
pub struct ProfilerSnapshotBody<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draw_calls: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fps: Option<f64>,
    pub frame_time_ms: f64,
    pub gc_alloc_kb: f64,
    pub label: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_mb: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<&'a str>,
}
