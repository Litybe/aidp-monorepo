//! The one reading of a run that says what a `gh.merge` may do.

use crate::models::enums::merge_authority::MergeAuthority;
use aidp_flows::approval::{holds_human_approval, merge_is_authorized, policy_merge_pin};
use aidp_flows::FlowState;

/// The authority of a merge; `manual` marks one asked by hand, `state` is `None` when unreadable.
pub(super) fn merge_authority(state: Option<&FlowState>, manual: bool) -> MergeAuthority {
    match state {
        _ if manual => MergeAuthority::Manual,
        Some(state) if holds_human_approval(state) => MergeAuthority::Human,
        Some(state) if merge_is_authorized(state) => {
            MergeAuthority::Policy(policy_merge_pin(state))
        }
        _ => MergeAuthority::Refused,
    }
}
