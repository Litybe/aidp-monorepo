//! A repository named `owner/name`.

use std::fmt;

/// Splits the owner from the name in `owner/name`.
pub const REPO_SEPARATOR: char = '/';
const URL_SEPARATORS: [char; 2] = ['/', ':'];
const GIT_SUFFIX: &str = ".git";
const EXTRA_CHARS: [char; 3] = ['-', '_', '.'];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoSlug {
    owner: String,
    name: String,
}

impl RepoSlug {
    /// Strict `owner/name`: one `/`, both parts non-empty and made of `[A-Za-z0-9._-]`.
    pub fn parse(value: &str) -> Option<Self> {
        let valid = |part: &str| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || EXTRA_CHARS.contains(&c))
        };
        let (owner, name) = value.split_once(REPO_SEPARATOR)?;
        (valid(owner) && valid(name)).then(|| Self::new(owner, name))
    }

    /// The repository a remote URL names, HTTPS or SSH; its characters are not checked.
    pub fn from_remote_url(url: &str) -> Option<Self> {
        let trimmed = url.trim();
        let trimmed = trimmed.strip_suffix(GIT_SUFFIX).unwrap_or(trimmed);
        let (rest, name) = trimmed.rsplit_once(URL_SEPARATORS)?;
        let (_, owner) = rest.rsplit_once(URL_SEPARATORS)?;
        (!owner.is_empty() && !name.is_empty()).then(|| Self::new(owner, name))
    }

    fn new(owner: &str, name: &str) -> Self {
        Self {
            owner: owner.to_string(),
            name: name.to_string(),
        }
    }

    pub fn owner(&self) -> &str {
        &self.owner
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

impl fmt::Display for RepoSlug {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}{REPO_SEPARATOR}{}", self.owner, self.name)
    }
}

#[cfg(test)]
#[path = "../tests/unit/repo_slug_tests.rs"]
mod tests;
