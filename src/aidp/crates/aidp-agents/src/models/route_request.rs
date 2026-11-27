use super::enums::route_kind::RouteKind;

/// What the matrix looks at for one launch: who asks, on which tier, and the text of the task.
#[derive(Debug, Clone, Default)]
pub struct RouteRequest {
    pub role: String,
    pub tier: Option<String>,
    pub kind: RouteKind,
    pub template: Option<String>,
    pub stage: Option<String>,
    pub prompt_chars: usize,
    pub text: String,
}
