use super::quota_window::QuotaWindow;

/// A provider's rate-limit snapshot: its status and the short and long windows it reports.
#[derive(Debug, Clone, PartialEq)]
pub struct QuotaUpdate {
    pub status: String,
    pub is_using_overage: bool,
    pub short_window: Option<QuotaWindow>,
    pub long_window: Option<QuotaWindow>,
}
