use serde::Serialize;
use std::path::PathBuf;

/// One entry of `aidp agents list`; field order is the printed key order.
#[derive(Serialize)]
pub struct RegisteredAgent {
    pub name: String,
    pub path: PathBuf,
}
