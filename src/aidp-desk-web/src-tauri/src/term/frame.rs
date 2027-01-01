use super::grid;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    pub(super) cols: u16,
    pub(super) rows: u16,
    pub(super) lines: Vec<Vec<grid::Run>>,
    pub(super) cursor: Option<grid::Cursor>,
    /// Lines scrolled back from the bottom (0 = live).
    pub(super) offset: usize,
    pub(super) title: Option<String>,
    pub(super) exit: Option<i32>,
    pub(super) dead: bool,
    pub(super) selected: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) lost: Option<String>,
}
