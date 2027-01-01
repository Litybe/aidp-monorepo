//! The GitHub repo list and the clone of a repo into the project roots.

use crate::models::constants::remote_sessions::{
    CLONE_DESTINATION_EXISTS_MESSAGE, GIT_DIR, REPO_DASH, REPO_PARENT_SEGMENT,
};
use crate::models::github_repo::GithubRepo;
use crate::projects::Project;
use aidp_gateway_base::models::constants::general_settings::KEY_CLONE_ROOT;
use aidp_util::repo_slug::RepoSlug;
use std::path::{Path, PathBuf};

/// What `POST /api/projects/clone` has to do for a destination.
#[derive(Debug, PartialEq, Eq)]
pub struct ClonePlan {
    pub dest: PathBuf,
    pub already_cloned: bool,
}

/// The repo name of a strictly valid `owner/name`.
pub fn validate_repo(repo: &str) -> Result<&str, &'static str> {
    let slug = RepoSlug::parse(repo)
        .filter(|_| !repo.starts_with(REPO_DASH) && !repo.contains(REPO_PARENT_SEGMENT))
        .ok_or("repo must look like owner/name")?;
    Ok(&repo[repo.len() - slug.name().len()..])
}

/// The roots to clone into: the `clone_root` of the user config when set, else `fallback`.
pub fn clone_roots(config: &serde_json::Value, fallback: Vec<PathBuf>) -> Vec<PathBuf> {
    match config
        .get(KEY_CLONE_ROOT)
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|root| !root.is_empty())
    {
        Some(root) => vec![PathBuf::from(root)],
        None => fallback,
    }
}

/// Where `name` is cloned (the first root) and whether a repository is already there.
pub fn plan_clone(roots: &[PathBuf], name: &str) -> Result<ClonePlan, &'static str> {
    let root = roots
        .first()
        .ok_or("no registered project to place the clone beside: register a project first")?;
    let dest = root.join(name);
    if dest.join(GIT_DIR).exists() {
        return Ok(ClonePlan {
            dest,
            already_cloned: true,
        });
    }
    if dest.exists() {
        return Err(CLONE_DESTINATION_EXISTS_MESSAGE);
    }
    Ok(ClonePlan {
        dest,
        already_cloned: false,
    })
}

/// Parses the `gh repo list` JSON and links each repo to the project of the same name.
pub fn parse_repos(json: &str, projects: &[Project]) -> anyhow::Result<Vec<GithubRepo>> {
    let mut repos: Vec<GithubRepo> = serde_json::from_str(json)?;
    for repo in &mut repos {
        repo.project_id = projects
            .iter()
            .find(|project| project.name.eq_ignore_ascii_case(&repo.name))
            .map(|project| project.id.clone());
    }
    Ok(repos)
}

/// The repos of the authenticated account.
pub fn list_repos(projects: &[Project]) -> anyhow::Result<Vec<GithubRepo>> {
    parse_repos(&aidp_integrations::gh::repo_list_json()?, projects)
}

/// Clones `repo` into `dest`.
pub fn clone_repo(repo: &str, dest: &Path) -> anyhow::Result<()> {
    aidp_integrations::gh::repo_clone(repo, dest)
}

#[cfg(test)]
#[path = "tests/units/github_repos_tests.rs"]
mod tests;
