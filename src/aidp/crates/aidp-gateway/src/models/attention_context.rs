use aidp_integrations::models::notifications_pr_config::NotificationsPrConfig;
use aidp_integrations::pr::BranchRules;

/// Everything besides the fetched data that attention processing reads.
pub struct AttentionContext<'a> {
    pub config: &'a NotificationsPrConfig,
    pub bot_authors: &'a [String],
    /// Rules of a `repo` base branch.
    pub rules: &'a dyn Fn(&str, &str) -> BranchRules,
}
