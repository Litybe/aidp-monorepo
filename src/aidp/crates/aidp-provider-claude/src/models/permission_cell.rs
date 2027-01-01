use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use serde_json::Value;

/// The input of each permission request awaiting an answer, by request id.
pub type PermissionCell = Arc<Mutex<BTreeMap<String, Value>>>;
