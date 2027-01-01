use aidp_flows::models::constants::{
    manual::PUBLISH_ACTION as ACTION_GIT_PUSH,
    merge::{MERGE_ACTION as ACTION_GH_MERGE, POLICY_ACTION as ACTION_APPROVALS_CHECK},
};
use aidp_gateway_base::models::constants::flow_actions::{
    ACTION_GIT_CHECKOUT, ACTION_GIT_RESTORE, ACTION_UNITY_READY, ACTION_UNITY_REFRESH,
    ACTION_UNITY_RESTORE, ACTION_UNITY_SYNC,
};

/// Actions every registry holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinAction {
    Noop,
    Fail,
    GitWorktree,
    GitBranch,
    GitCheckout,
    GitRestore,
    GitPush,
    GhPrCreate,
    GhPrReady,
    GhMerge,
    /// Dispatches a workflow, waits for its run and fetches its artifact.
    GhWorkflowRun,
    GhIssueLabel,
    GhIssueComment,
    /// Posts a report on the pull request, where the fix stage reads the review.
    GhPrComment,
    WorktreeRemove,
    /// Dev flow done: the ticket enters the `to-test` phase (label and phase).
    TicketToTest,
    /// One compile gate of the open Unity editor, right after `git.checkout` of a test flow.
    UnityRefresh,
    /// Branch sync, editor open and compile refresh of the project checkout before the test stage.
    UnityReady,
    /// Local editor sync of the project checkout on the ticket branch.
    UnitySync,
    /// Local editor sync of the project checkout back to the base branch.
    UnityRestore,
    /// Failed test: raises the bug issue under the ticket and makes the ticket wait for it.
    BugCreate,
    /// Closes the ticket's issue (a bug merged into its parent branch).
    GhIssueClose,
    /// Asks the approvals policy whether the pull request may merge without a person.
    ApprovalsCheck,
}

impl BuiltinAction {
    /// Every action the registry registers by name.
    pub const ALL: [BuiltinAction; 23] = [
        BuiltinAction::Noop,
        BuiltinAction::Fail,
        BuiltinAction::GitWorktree,
        BuiltinAction::GitBranch,
        BuiltinAction::GitCheckout,
        BuiltinAction::GitRestore,
        BuiltinAction::GitPush,
        BuiltinAction::GhPrCreate,
        BuiltinAction::GhPrReady,
        BuiltinAction::GhMerge,
        BuiltinAction::GhWorkflowRun,
        BuiltinAction::GhIssueLabel,
        BuiltinAction::GhIssueComment,
        BuiltinAction::GhPrComment,
        BuiltinAction::WorktreeRemove,
        BuiltinAction::TicketToTest,
        BuiltinAction::UnityRefresh,
        BuiltinAction::UnityReady,
        BuiltinAction::UnitySync,
        BuiltinAction::UnityRestore,
        BuiltinAction::BugCreate,
        BuiltinAction::GhIssueClose,
        BuiltinAction::ApprovalsCheck,
    ];

    /// The registry name of the action.
    pub const fn as_str(self) -> &'static str {
        match self {
            BuiltinAction::Noop => "noop",
            BuiltinAction::Fail => "fail",
            BuiltinAction::GitWorktree => "git.worktree",
            BuiltinAction::GitBranch => "git.branch",
            BuiltinAction::GitCheckout => ACTION_GIT_CHECKOUT,
            BuiltinAction::GitRestore => ACTION_GIT_RESTORE,
            BuiltinAction::GitPush => ACTION_GIT_PUSH,
            BuiltinAction::GhPrCreate => "gh.pr_create",
            BuiltinAction::GhPrReady => "gh.pr_ready",
            BuiltinAction::GhMerge => ACTION_GH_MERGE,
            BuiltinAction::GhWorkflowRun => "gh.workflow_run",
            BuiltinAction::GhIssueLabel => "gh.issue_label",
            BuiltinAction::GhIssueComment => "gh.issue_comment",
            BuiltinAction::GhPrComment => "gh.pr_comment",
            BuiltinAction::WorktreeRemove => "worktree.remove",
            BuiltinAction::TicketToTest => "ticket.to_test",
            BuiltinAction::UnityRefresh => ACTION_UNITY_REFRESH,
            BuiltinAction::UnityReady => ACTION_UNITY_READY,
            BuiltinAction::UnitySync => ACTION_UNITY_SYNC,
            BuiltinAction::UnityRestore => ACTION_UNITY_RESTORE,
            BuiltinAction::BugCreate => "bug.create",
            BuiltinAction::GhIssueClose => "gh.issue_close",
            BuiltinAction::ApprovalsCheck => ACTION_APPROVALS_CHECK,
        }
    }
}
