use serde::Serialize;

/// The data of a `gateway.rate_limit` event: the utilization of each window, `null` when unknown.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RateLimitEvent<'a> {
    pub five_hour: Option<f64>,
    pub is_using_overage: bool,
    pub seven_day: Option<f64>,
    pub status: &'a str,
}
