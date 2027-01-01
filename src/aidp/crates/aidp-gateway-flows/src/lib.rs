//! The ticket flow layer of the gateway daemon: the flow executor, its store and recovery, and
//! the pull request status it reads.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

#[cfg(test)]
use aidp_gateway_runs::native_runs;
pub mod models;

pub mod flows;
pub mod prs;

#[cfg(test)]
#[path = "../tests/unit/pr_status_fixture.rs"]
mod pr_status_fixture;
