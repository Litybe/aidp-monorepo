use crate::models::live_window::LiveWindow;
use serde::Serialize;

/// The last rate limit the provider reported.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveRateLimit<'a> {
    pub status: &'a str,
    pub is_using_overage: bool,
    pub five_hour: Option<LiveWindow>,
    pub seven_day: Option<LiveWindow>,
    pub observed_at: Option<String>,
}
