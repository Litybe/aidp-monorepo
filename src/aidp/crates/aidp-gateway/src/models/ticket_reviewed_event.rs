use serde::Serialize;

/// Bus payload of `ticket.reviewed`.
#[derive(Serialize)]
pub struct TicketReviewedEvent<'a> {
    pub key: &'a str,
    pub pr: &'a str,
}
