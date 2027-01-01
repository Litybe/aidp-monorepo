use std::io::Write;
use std::sync::{Arc, Mutex};

/// The child's input, gone once closed.
pub type StdinCell = Arc<Mutex<Option<Box<dyn Write + Send>>>>;
