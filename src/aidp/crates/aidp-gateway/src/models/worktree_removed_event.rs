use serde::Serialize;

/// Bus payload of `worktree.removed`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeRemovedEvent<'a> {
    pub key: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub salvaged_ref: Option<&'a str>,
}
