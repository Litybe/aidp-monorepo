use serde::Serialize;

/// Sessions of the daemon by what needs a look.
#[derive(Serialize)]
pub struct SessionCounts {
    pub running: usize,
    pub orphaned: usize,
}
