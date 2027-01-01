/// Whether a garbage collection writes what it finds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GcMode {
    Preview,
    Apply,
}
