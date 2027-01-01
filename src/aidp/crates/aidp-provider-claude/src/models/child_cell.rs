use std::sync::{Arc, Mutex};

use aidp_core::process_runner::SpawnedChild;

/// The running child, taken once it is reaped.
pub type ChildCell = Arc<Mutex<Option<Box<dyn SpawnedChild>>>>;
