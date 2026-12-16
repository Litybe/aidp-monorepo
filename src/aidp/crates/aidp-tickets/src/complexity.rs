//! Ticket complexity, kept as one `complexity:<size>` label so it survives every store round trip.

use crate::model::Ticket;
use crate::models::constants::complexity::{COMPLEXITY_LABEL_PREFIX, COMPLEXITY_SIZES};

/// The complexity of `ticket`, when it carries a valid `complexity:<size>` label.
pub fn of(ticket: &Ticket) -> Option<&'static str> {
    ticket.labels.iter().find_map(|label| {
        let size = label.strip_prefix(COMPLEXITY_LABEL_PREFIX)?;
        COMPLEXITY_SIZES
            .iter()
            .copied()
            .find(|known| *known == size)
    })
}

/// Replaces the complexity label of `ticket` by `size`, or drops it for `None`;
/// an unknown size is an error and changes nothing.
pub fn set(ticket: &mut Ticket, size: Option<&str>) -> anyhow::Result<()> {
    if let Some(size) = size {
        anyhow::ensure!(
            COMPLEXITY_SIZES.contains(&size),
            "complexity must be one of {}",
            COMPLEXITY_SIZES.join(", ")
        );
    }
    ticket
        .labels
        .retain(|label| !label.starts_with(COMPLEXITY_LABEL_PREFIX));
    if let Some(size) = size {
        ticket
            .labels
            .push(format!("{COMPLEXITY_LABEL_PREFIX}{size}"));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/complexity_tests.rs"]
mod tests;
