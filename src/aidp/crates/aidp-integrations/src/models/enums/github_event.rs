use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// GitHub webhook events the daemon reacts to; GitHub sends others, which `from_label` leaves out.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum GithubEvent {
        PullRequest = "pull_request",
        PullRequestReview = "pull_request_review",
        PullRequestReviewComment = "pull_request_review_comment",
        PullRequestReviewThread = "pull_request_review_thread",
        IssueComment = "issue_comment",
        CheckRun = "check_run",
        CheckSuite = "check_suite",
        WorkflowRun = "workflow_run",
        Status = "status",
    }
}
