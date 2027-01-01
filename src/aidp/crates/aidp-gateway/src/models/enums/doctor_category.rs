use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// The known pipeline failures a diagnosis classifies an incident into.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum DoctorCategory {
        /// The report stage answered `needs_review` while the PR exists and the recheck is clean.
        FalseFailure = "false_failure",
        /// The run ended but the flow step stayed `running`.
        RunEndedFlowRunning = "run_ended_flow_running",
        /// A Unity reimport read as a frozen editor (silent heartbeat).
        UnityReimportNotFrozen = "unity_reimport_not_frozen",
        /// The editor is really stuck behind a modal window.
        UnityModalDialog = "unity_modal_dialog",
        /// A step waits for budget forever, with nothing journaled.
        BudgetWaitSilent = "budget_wait_silent",
        /// The worktree cap is full of blocked tickets.
        WorktreeCapSaturated = "worktree_cap_saturated",
        /// The ticket is tied to a dead flow and skipped as `owned-by-flow`.
        DeadFlowOwnership = "dead_flow_ownership",
        /// An add/add conflict on the `.meta` of a folder several PRs created.
        MetaAddAddConflict = "meta_add_add_conflict",
        /// `gh pr update-branch --rebase` conflicts while the final state does not.
        RebaseConflictOnly = "rebase_conflict_only",
        /// The head moved between the read and the merge.
        HeadMovedBeforeMerge = "head_moved_before_merge",
        /// A defect of the harness itself: a patch is proposed, never applied.
        HarnessDefect = "harness_defect",
        /// A failure of the product, not of the pipeline.
        ProductBug = "product_bug",
        /// The MCP server did not answer in time (`CONNECT_TIMEOUT`).
        McpConnectTimeout = "mcp_connect_timeout",
        /// The Unity compile gate timed out.
        UnityCompileTimeout = "unity_compile_timeout",
        /// The agent session was lost.
        SessionLost = "session_lost",
        /// The provider's API is overloaded or rate limited.
        ApiOverloaded = "api_overloaded",
        /// A branch changed the test infrastructure (scene, package, project setting) and broke every test.
        TestInfraRegression = "test_infra_regression",
        /// The branch lags behind `main` and no longer merges or compiles with it.
        BranchBehindMain = "branch_behind_main",
        /// The same failure hits several tickets: the harness is at fault, not a game ticket.
        SharedHarnessFailure = "shared_harness_failure",
        /// A proven defect of the game the earlier bugs did not fix.
        RealDefect = "real_defect",
        #[default]
        #[serde(other)]
        Other = "other",
    }
}
