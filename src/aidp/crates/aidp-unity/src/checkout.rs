//! Git moves shared by `ready` and `sync`: editor noise, branch checkout, fast-forward.

use crate::error::UnityError;
use crate::git::{git, git_succeeds};
use crate::models::constants::ready::*;
use crate::models::constants::sync::*;
use crate::models::enums::CheckoutRule;
use aidp_core::models::constants::git::{CHECKOUT, LOCAL_REF_PREFIX, QUIET_FLAG, TRACK_FLAG};
use aidp_core::process_runner::ProcessRunner;
use std::path::Path;

/// True when a change to `path` is editor noise by its name alone. `Ready` takes every settings
/// asset, `Sync` only the direct ones, plus the package lock.
pub fn is_editor_noise(path: &str, rule: CheckoutRule) -> bool {
    let settings = path
        .strip_prefix(SETTINGS_PREFIX)
        .filter(|rest| rest.ends_with(SETTINGS_SUFFIX));
    match rule {
        CheckoutRule::Ready => settings.is_some(),
        CheckoutRule::Sync => {
            path == NEVER_COMMIT
                || path == PACKAGES_LOCK
                || settings.is_some_and(|rest| !rest.contains(PATH_SLASH))
        }
    }
}

/// Puts the checkout on `branch`, creating it from `origin` when it has to. `Sync` also accepts a
/// ref that is not a branch, and resets a branch its plain checkout refuses.
pub fn checkout_branch(
    runner: &dyn ProcessRunner,
    project: &Path,
    branch: &str,
    rule: CheckoutRule,
) -> Result<(), UnityError> {
    let remote = format!("{GIT_REMOTE_PREFIX}{branch}");
    match rule {
        CheckoutRule::Ready => {
            let local = format!("{LOCAL_REF_PREFIX}{branch}");
            let verify = [GIT_VERIFY[0], GIT_VERIFY[1], QUIET_FLAG, &local];
            if git_succeeds(runner, project, &verify) {
                git(runner, project, &[CHECKOUT, branch])?;
            } else {
                let create = [CHECKOUT, GIT_CHECKOUT_NEW, branch, TRACK_FLAG, &remote];
                git(runner, project, &create)?;
            }
        }
        CheckoutRule::Sync => {
            if !git_succeeds(runner, project, &[CHECKOUT, branch]) {
                let reset = [CHECKOUT, GIT_CHECKOUT_FORCE_NEW, branch, &remote];
                git(runner, project, &reset)?;
            }
        }
    }
    Ok(())
}

/// Fast-forwards the current branch to `origin/branch`.
pub fn fast_forward(
    runner: &dyn ProcessRunner,
    project: &Path,
    branch: &str,
) -> Result<(), UnityError> {
    let remote = format!("{GIT_REMOTE_PREFIX}{branch}");
    git(
        runner,
        project,
        &[GIT_MERGE_FF_ONLY[0], GIT_MERGE_FF_ONLY[1], &remote],
    )?;
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/checkout_tests.rs"]
mod tests;
