use aidp_core::models::enums::diff_side::DiffSide;

/// The line, or lines from `start_line`, an inline comment points at in a file of a diff.
pub(crate) struct LineTarget<'a> {
    pub(crate) path: &'a str,
    pub(crate) line: u32,
    pub(crate) side: DiffSide,
    pub(crate) start_line: Option<u32>,
}
