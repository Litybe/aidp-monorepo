/// A run whose detail was purged: its id and directory.
#[derive(Debug, Clone)]
pub struct PurgedRun {
    pub run_id: String,
    pub run_dir: String,
}
