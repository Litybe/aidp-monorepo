use serde::Serialize;

/// Body of the update apply call.
#[derive(Serialize)]
pub struct UpdateApplyBody<'a> {
    pub when: &'a str,
}
