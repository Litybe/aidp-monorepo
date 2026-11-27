//! The GitHub repo list and the clone of a repo into the project roots.

use crate::models::constants::remote_sessions::{
    CLONE_DESTINATION_EXISTS_MESSAGE, GIT_DIR, NO_CLONE_ROOT_MESSAGE, REPO_DASH, REPO_EXTRA_CHARS,
    REPO_INVALID_MESSAGE, REPO_PARENT_SEGMENT, REPO_SEPARATOR,
};
use crate::models::github_repo::GithubRepo;
use crate::projects::Project;
use std::path::{Path, PathBuf};

/// What `POST /api/projects/clone` has to do for a destination.
#[derive(Debug, PartialEq, Eq)]
pub struct ClonePlan {
    pub dest: PathBuf,
    pub already_cloned: bool,
}

/// The repo name of a strictly valid `owner/name`.
pub fn validate_repo(repo: &str) -> Result<&str, &'static str> {
    let allowed = |segment: &str| {
        !segment.is_empty()
            && segment.chars().all(|c| {
                c.is_ascii_alphanumeric() || c == REPO_DASH || REPO_EXTRA_CHARS.contains(&c)
            })
    };
    let (owner, name) = repo
        .split_once(REPO_SEPARATOR)
        .ok_or(REPO_INVALID_MESSAGE)?;
    let valid = allowed(owner)
        && allowed(name)
        && !repo.starts_with(REPO_DASH)
        && !repo.contains(REPO_PARENT_SEGMENT);
    if valid {
        Ok(name)
    } else {
        Err(REPO_INVALID_MESSAGE)
    }
}

/// Where `name` is cloned (the first root) and whether a repository is already there.
pub fn plan_clone(roots: &[PathBuf], name: &str) -> Result<ClonePlan, &'static str> {
    let root = roots.first().ok_or(NO_CLONE_ROOT_MESSAGE)?;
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
