use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// The actions the daemon accepts from a diagnosis. Anything else is refused.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum DoctorAction {
        RetryStep = "retry_step",
        RequeueToTest = "requeue_to_test",
        RequeueDev = "requeue_dev",
        /// Only when the flow is terminal.
        AbortDeadFlowAndRequeue = "abort_dead_flow_and_requeue",
        /// `gh pr update-branch` by merge, never by rebase.
        UpdatePrBranch = "update_pr_branch",
        /// Only when the holder is terminal.
        ReleaseUnityLock = "release_unity_lock",
        /// Raises a bug issue under the ticket, through `aidp flow bug-create` (same marker, same cap).
        CreateBugTicket = "create_bug_ticket",
        /// Opens a pull request on the harness repository from a patch; never merges.
        OpenHarnessPr = "open_harness_pr",
        /// Puts back from `origin/main` the test-infrastructure files a branch broke, on the branch, then reruns its test.
        RestoreTestInfra = "restore_test_infra",
        /// Closes the modal window that blocks the Unity editor of the project, then resumes the step.
        DismissUnityModal = "dismiss_unity_modal",
        /// Resumes a Unity compile gate step with a longer wait, for that run only.
        ExtendUnityWait = "extend_unity_wait",
        /// Counts a report or verdict step as passed when the pull request exists and the recheck is clean.
        MarkStepPassed = "mark_step_passed",
        /// Reads again the state of a step whose run ended, without resuming the run.
        ReconcileStep = "reconcile_step",
        /// Evaluates again the budget guard of a step that waits for budget.
        NudgeBudget = "nudge_budget",
        /// Removes the worktrees of the flows that are terminal or blocked for long.
        PruneWorktrees = "prune_worktrees",
        /// Merges `origin/main` into the pull request branch, keeping main's `.meta` files on add/add conflicts.
        ResolveMetaConflict = "resolve_meta_conflict",
        /// Reads the pull request head again and runs the `gh.merge` step again, never forcing.
        RetryMergeStep = "retry_merge_step",
        /// Cancels the orphan session of a stuck step, then reconciles it.
        KillStaleSession = "kill_stale_session",
        /// Resumes a paused run from a named stage, discarding that stage and the later ones.
        RetryFromStage = "retry_from_stage",
        /// Resumes a run with the fallback model of the settings after the provider stayed overloaded.
        RetryWithFallback = "retry_with_fallback",
        /// Skips the current step when its template marks it `optional`.
        SkipOptionalStep = "skip_optional_step",
        /// Pushes a clean copy of the pull request branch, rebuilt from `origin/main`, to `doctor/rebuild/<incident>`.
        RebuildBranch = "rebuild_branch",
        None = "none",
    }
}

impl DoctorAction {
    /// The allowed action named `text`; `None` for any name outside the list.
    pub fn parse(text: &str) -> Option<Self> {
        Self::from_label(text.trim())
    }

    /// True for the actions that undo themselves or change nothing lasting: a lower confidence
    /// is enough to run them.
    pub const fn is_reversible(self) -> bool {
        matches!(
            self,
            Self::RetryStep
                | Self::RequeueToTest
                | Self::RequeueDev
                | Self::ExtendUnityWait
                | Self::ReconcileStep
                | Self::NudgeBudget
        )
    }
}
