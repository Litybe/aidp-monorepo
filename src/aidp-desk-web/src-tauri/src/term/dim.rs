use alacritty_terminal::grid::Dimensions;

/// (cols, rows) of a terminal before its page reports its size.
pub(super) const DEFAULT_SIZE: (u16, u16) = (100, 30);

/// Grid size in cells (what `Term` needs from a size).
pub(super) struct Dim {
    pub(super) cols: usize,
    pub(super) rows: usize,
}

impl Dimensions for Dim {
    fn total_lines(&self) -> usize {
        self.rows
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.cols
    }
}
