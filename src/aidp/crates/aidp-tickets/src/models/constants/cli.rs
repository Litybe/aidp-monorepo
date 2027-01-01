/// JSON key marking a ticket whose detail was purged, added to the ticket object.
pub const DETAIL_PURGED_FIELD: &str = "detailPurged";

/// Reserved service name under which unroutable tickets are parked.
pub const UNROUTED_SERVICE: &str = "unrouted";

/// Reason recorded when a cancellation is given none.
pub const DEFAULT_CANCEL_REASON: &str = "cancelled-by-user";
