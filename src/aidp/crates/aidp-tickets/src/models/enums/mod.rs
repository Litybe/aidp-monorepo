pub mod adoption_reason;
pub mod blocked_reason;
pub mod budget_route;
pub mod cli_error;
pub(crate) mod config_error;
pub mod dispatcher_launch;
pub mod dispatcher_mode;
pub mod issue_state;
pub mod launch_detail;
pub mod launch_failure;
pub mod links_error;
pub mod note_error;
pub mod origin_kind;
pub mod port_error;
pub mod pr_state;
pub mod state_label;
pub mod ticket_error;
pub mod unknown_policy;
pub mod unknown_policy_setting;
pub mod verdict_kind;
pub mod word_error;

#[cfg(test)]
#[path = "../../../tests/unit/launch_failure_tests.rs"]
mod launch_failure_tests;

#[cfg(test)]
#[path = "../../../tests/unit/dispatcher_launch_tests.rs"]
mod dispatcher_launch_tests;
