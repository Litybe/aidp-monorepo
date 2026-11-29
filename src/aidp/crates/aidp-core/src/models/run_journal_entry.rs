/// One row of the `transitions` journal a run write appends in its own transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunJournalEntry {
    /// `None` journals the run itself; `Some(index)` journals the stage row at `index` of the view.
    pub stage_row: Option<usize>,
    pub event: u8,
    pub to_state: u8,
}
