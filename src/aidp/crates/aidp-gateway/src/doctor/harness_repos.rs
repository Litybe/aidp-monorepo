//! Which repositories a harness patch may target, and where their local clones are.
//! A clone is trusted only when its `origin` remote names the repository.

use crate::doctor::ports::{DoctorSettings, HarnessRepos};
use aidp_core::models::constants::git::ORIGIN_REMOTE as CLONE_REMOTE;
use aidp_core::process_runner::ProcessRunner;
use aidp_core::tool_client::{ToolClient, ToolError};
use aidp_gateway_base::models::constants::doctor::{
    HARNESS_REPOS, HARNESS_REPO_AIDP, HARNESS_REPO_SKILL,
};
use aidp_integrations::models::constants::github_asset::GITHUB_HOST;
use aidp_tickets::config::DoctorConfig;
use aidp_util::env::ENV_SOURCE_ROOT;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The allowed repository `name` is, with the spelling of the allowlist (the built-in ones, then
/// `doctor.harness_repos`); the match ignores case.
pub fn canonical_repo(name: &str, settings: &DoctorConfig) -> Option<String> {
    HARNESS_REPOS
        .iter()
        .copied()
        .chain(settings.harness_repos.keys().map(String::as_str))
        .find(|known| known.eq_ignore_ascii_case(name.trim()))
        .map(str::to_string)
}

/// `owner/name` of a GitHub remote URL (URL or scp form, optional `.git`), lower-cased.
/// The host must be exactly `github.com`.
pub fn remote_repo(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches('/').to_ascii_lowercase();
    let (authority, path) = match url.split_once("://") {
        Some(("https" | "http" | "ssh" | "git", rest)) => rest.split_once('/')?,
        Some(_) => return None,
        None => url.split_once(':')?,
    };
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    if host != GITHUB_HOST || authority.contains(['/', '\\', '?', '#']) {
        return None;
    }
    let path = path.trim_start_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, name) = path.split_once('/')?;
    if owner.is_empty() || name.is_empty() || name.contains('/') {
        return None;
    }
    Some(format!("{owner}/{name}"))
}

/// The clone when it is a git repository whose `origin` names `repo`, else why not.
fn verified(runner: &dyn ProcessRunner, repo: &str, clone: &Path) -> Result<PathBuf, String> {
    if !clone.join(".git").exists() {
        return Err(format!("{} is not a git repository", clone.display()));
    }
    let url = ToolClient::git(runner, clone)
        .text(&["remote", "get-url", CLONE_REMOTE])
        .map_err(|error| match error {
            ToolError::NotStarted { source, .. } => {
                format!("git cannot run in {}: {source}", clone.display())
            }
            ToolError::Failed { .. } => {
                format!("{} has no `{CLONE_REMOTE}` remote", clone.display())
            }
        })?;
    match remote_repo(&url) {
        Some(found) if found.eq_ignore_ascii_case(repo) => Ok(clone.to_path_buf()),
        _ => Err(format!(
            "`{CLONE_REMOTE}` of {} is `{url}`, not `{repo}`",
            clone.display()
        )),
    }
}

/// The unverified clone of `repo`: the config entry, else the environment's.
fn candidate(
    repo: &str,
    settings: &DoctorConfig,
    source: &Option<PathBuf>,
    skill: &Option<PathBuf>,
) -> Result<PathBuf, String> {
    let configured = settings
        .harness_repos
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(repo))
        .map(|(_, path)| PathBuf::from(path));
    if let Some(path) = configured {
        return if path.exists() {
            Ok(path)
        } else {
            Err(format!("configured path {} does not exist", path.display()))
        };
    }
    if repo.eq_ignore_ascii_case(HARNESS_REPO_AIDP) {
        source
            .clone()
            .ok_or_else(|| format!("{ENV_SOURCE_ROOT} is not set"))
    } else if repo.eq_ignore_ascii_case(HARNESS_REPO_SKILL) {
        skill
            .clone()
            .ok_or_else(|| "the skill root is unknown".to_string())
    } else {
        Err("no `doctor.harness_repos` entry".to_string())
    }
}

/// Resolves a repository to its verified local clone. `settings` is read at each call, so a
/// config edit applies without a restart.
pub fn resolver(
    settings: DoctorSettings,
    source: Option<PathBuf>,
    skill: Option<PathBuf>,
) -> HarnessRepos {
    resolver_on(aidp_core::host_runner::current(), settings, source, skill)
}

/// [`resolver`] reading each clone's remote through `runner`.
fn resolver_on(
    runner: Arc<dyn ProcessRunner>,
    settings: DoctorSettings,
    source: Option<PathBuf>,
    skill: Option<PathBuf>,
) -> HarnessRepos {
    Arc::new(move |repo: &str| {
        let config = settings();
        match candidate(repo, &config, &source, &skill)
            .and_then(|clone| verified(runner.as_ref(), repo, &clone))
        {
            Ok(clone) => Some(clone),
            Err(reason) => {
                tracing::warn!(%repo, %reason, "no usable local clone of harness repository");
                None
            }
        }
    })
}

#[cfg(test)]
#[path = "../../tests/unit/harness_repos_tests.rs"]
mod tests;
