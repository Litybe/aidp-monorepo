use crate::squad_prs::SquadPrsCache;
use std::sync::Arc;

/// The caches and local stores the pull request routes read.
pub(crate) struct PrStores {
    pub(crate) squad_prs: SquadPrsCache,
    pub(crate) pr_marks: crate::pr_marks::PrMarks,
    pub(crate) pr_attention: crate::pr_attention::PrAttention,
    pub(crate) pr_comment_state: crate::pr_comment_state::PrCommentState,
    pub(crate) pr_drafts: crate::pr_drafts::PrDrafts,
    pub(crate) pr_viewed: crate::pr_viewed::PrViewed,
    pub(crate) pr_fix_trackings: Arc<crate::pr_fix_tracking::PrFixTrackings>,
}
