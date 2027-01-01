use super::dim::DEFAULT_SIZE;

pub(super) struct Meta {
    pub(super) exit: Option<i32>,
    pub(super) title: Option<String>,
    pub(super) dead: bool,
    /// (cols, rows) of the grid.
    pub(super) size: (u16, u16),
    /// Why the last keystrokes or resize did not reach a remote terminal.
    pub(super) lost: Option<String>,
}

impl Default for Meta {
    fn default() -> Self {
        Meta {
            exit: None,
            title: None,
            dead: false,
            size: DEFAULT_SIZE,
            lost: None,
        }
    }
}
