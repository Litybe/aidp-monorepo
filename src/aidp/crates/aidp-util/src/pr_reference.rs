//! A pull request named in text: its URL or `#123`.

use crate::repo_slug::RepoSlug;

const PULL_SEGMENT: &str = "/pull/";
const GITHUB_HOST: &str = "github.com/";
const REFERENCE_PREFIX: char = '#';

/// The number `text` names, with the repository when it is a `github.com` pull request URL.
pub fn pr_reference(text: &str) -> Option<(Option<RepoSlug>, u64)> {
    let text = text.trim().trim_end_matches('/');
    let Some((head, tail)) = text.rsplit_once(PULL_SEGMENT) else {
        let number = text.strip_prefix(REFERENCE_PREFIX)?.parse().ok()?;
        return Some((None, number));
    };
    let digits = tail.split(|c: char| !c.is_ascii_digit()).next()?;
    let repository = head
        .split_once(GITHUB_HOST)
        .and_then(|(_, repository)| RepoSlug::parse(repository.trim_matches('/')));
    Some((repository, digits.parse().ok()?))
}

#[cfg(test)]
#[path = "../tests/unit/pr_reference_tests.rs"]
mod tests;
