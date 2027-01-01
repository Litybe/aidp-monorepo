//! GitHub issues through the `gh` CLI: the adapter of [`aidp_tickets::models::github_port::GithubPort`].
//!
//! Reads go through `gh issue list --json` (the CLI paginates) and `gh api` GETs; writes
//! (labels, comments) go through `gh api` with a JSON body file, never a body on argv.

use crate::integration_error::gh_says_not_found;
use crate::models::enums::wire_label::WireLabel;
use crate::models::wire_issue::WireIssue;
use crate::models::wire_milestone::WireMilestone;
use crate::models::wire_rest_reply::WireRestReply;
use crate::pr_writes::{run_gh, send, strings};
use crate::IntegrationError;
use aidp_core::process_runner::{OsProcessRunner, ProcessRunner};
use aidp_core::DomainError;
use aidp_tickets::models::created_issue::{CreatedIssue, SubIssue};
use aidp_tickets::models::enums::issue_state::IssueState;
use aidp_tickets::models::github_issue::{GithubIssue, IssueDependency};
use aidp_tickets::models::github_port::GithubPort;
use aidp_tickets::models::milestone::Milestone;
use aidp_util::url::encode_segment;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;

/// Fields requested from `gh issue list`.
const LIST_FIELDS: &str = "number,title,body,labels,milestone,state,url,createdAt,updatedAt";

/// `gh api` JSON bodies.
#[derive(Serialize)]
struct LabelsBody<'a> {
    labels: &'a [String],
}

#[derive(Serialize)]
struct NewIssueBody<'a> {
    title: &'a str,
    body: &'a str,
    labels: &'a [String],
}

#[derive(Serialize)]
struct SubIssueBody {
    sub_issue_id: u64,
}

#[derive(Serialize)]
struct CloseBody {
    state: &'static str,
    state_reason: &'static str,
}

#[derive(Serialize)]
struct CommentBody<'a> {
    body: &'a str,
}

/// The GitHub issue port over `gh`. `runner` is swapped for a scripted one in tests.
pub struct GhIssuePort {
    runner: Arc<dyn ProcessRunner>,
}

impl Default for GhIssuePort {
    fn default() -> Self {
        Self::new()
    }
}

impl GhIssuePort {
    /// The port over the real `gh`.
    pub fn new() -> Self {
        Self {
            runner: crate::gh::injected_runner().unwrap_or_else(|| Arc::new(OsProcessRunner)),
        }
    }

    /// The port over `runner`.
    pub fn with_runner(runner: Arc<dyn ProcessRunner>) -> Self {
        Self { runner }
    }

    fn gh(&self, args: Vec<String>) -> Result<String, IntegrationError> {
        run_gh(self.runner.as_ref(), args)
    }

    /// A GET that reads "not found" as `None`.
    fn get_optional(&self, path: &str) -> anyhow::Result<Option<Value>> {
        match self.gh(strings(&["api", path])) {
            Ok(text) => Ok(Some(serde_json::from_str(&text)?)),
            Err(IntegrationError::Domain(DomainError::Upstream(message)))
                if gh_says_not_found(&message) =>
            {
                Ok(None)
            }
            Err(e) => Err(e.into()),
        }
    }
}

fn timestamp(text: Option<&str>) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(text?)
        .ok()
        .map(|parsed| parsed.with_timezone(&Utc))
}

/// Label names of an issue: `gh issue list` gives `[{name}]`, the REST API the same.
fn labels_of(labels: Vec<WireLabel>) -> Vec<String> {
    labels
        .into_iter()
        .filter_map(|label| match label {
            WireLabel::Bare(name) | WireLabel::Named { name } => Some(name),
            WireLabel::Other(_) => None,
        })
        .collect()
}

/// The milestone of an issue; `gh issue list` says `dueOn`, the REST API `due_on`.
fn milestone_of(milestone: WireMilestone) -> Option<Milestone> {
    let title = milestone.title.filter(|title| !title.is_empty())?;
    Some(Milestone {
        title,
        number: milestone.number,
        due_on: timestamp(milestone.due_on_cli.as_deref())
            .or_else(|| timestamp(milestone.due_on.as_deref())),
    })
}

fn issue_of(value: &Value) -> WireIssue {
    WireIssue::deserialize(value).unwrap_or_default()
}

fn state_of(state: Option<&str>) -> IssueState {
    IssueState::from_wire(state.unwrap_or_default())
}

/// One issue from either `gh issue list --json` or the REST API.
pub fn issue_from_json(value: &Value) -> Option<GithubIssue> {
    let issue = issue_of(value);
    Some(GithubIssue {
        number: issue.number?,
        title: issue.title.unwrap_or_default(),
        body: issue.body.unwrap_or_default(),
        labels: labels_of(issue.labels),
        milestone: issue.milestone.and_then(milestone_of),
        state: state_of(issue.state.as_deref()),
        url: issue
            .url
            .filter(|url| !url.is_empty())
            .or(issue.html_url)
            .unwrap_or_default(),
        created_at: timestamp(issue.created_at_cli.as_deref())
            .or_else(|| timestamp(issue.created_at.as_deref())),
        updated_at: timestamp(issue.updated_at_cli.as_deref())
            .or_else(|| timestamp(issue.updated_at.as_deref())),
    })
}

/// `owner/name` out of a REST `repository_url` (`https://api.github.com/repos/o/r`).
fn repo_of_url(url: &str) -> Option<String> {
    let (_, rest) = url.split_once("/repos/")?;
    Some(rest.trim_end_matches('/').to_string())
}

impl GithubPort for GhIssuePort {
    fn list_open(&self, repo: &str, limit: u32) -> anyhow::Result<Vec<GithubIssue>> {
        let output = self.gh(strings(&[
            "issue",
            "list",
            "--repo",
            repo,
            "--state",
            "open",
            "--limit",
            &limit.to_string(),
            "--json",
            LIST_FIELDS,
        ]))?;
        let items: Vec<Value> = serde_json::from_str(&output)?;
        Ok(items.iter().filter_map(issue_from_json).collect())
    }

    fn view(&self, repo: &str, number: u64) -> anyhow::Result<Option<GithubIssue>> {
        let path = format!("repos/{repo}/issues/{number}");
        Ok(self.get_optional(&path)?.as_ref().and_then(issue_from_json))
    }

    fn blocked_by(&self, repo: &str, number: u64) -> anyhow::Result<Vec<IssueDependency>> {
        let path = format!("repos/{repo}/issues/{number}/dependencies/blocked_by");
        let Some(Value::Array(items)) = self.get_optional(&path)? else {
            return Ok(Vec::new());
        };
        Ok(items
            .iter()
            .filter_map(|item| {
                let item = issue_of(item);
                Some(IssueDependency {
                    number: item.number?,
                    repo: item
                        .repository_url
                        .as_deref()
                        .and_then(repo_of_url)
                        .unwrap_or_else(|| repo.to_string()),
                    state: state_of(item.state.as_deref()),
                })
            })
            .collect())
    }

    fn edit_labels(
        &self,
        repo: &str,
        number: u64,
        add: &[String],
        remove: &[String],
    ) -> anyhow::Result<()> {
        if !add.is_empty() {
            send(
                self.runner.as_ref(),
                "POST",
                format!("repos/{repo}/issues/{number}/labels"),
                Some(&LabelsBody { labels: add }),
            )?;
        }
        for label in remove {
            let path = format!(
                "repos/{repo}/issues/{number}/labels/{}",
                encode_segment(label)
            );
            match send(self.runner.as_ref(), "DELETE", path, None::<&()>) {
                Ok(_) => {}
                // A label already gone is the state we wanted.
                Err(IntegrationError::Domain(DomainError::Upstream(message)))
                    if gh_says_not_found(&message) => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }

    fn comment(&self, repo: &str, number: u64, body: &str) -> anyhow::Result<Option<String>> {
        let reply = send(
            self.runner.as_ref(),
            "POST",
            format!("repos/{repo}/issues/{number}/comments"),
            Some(&CommentBody { body }),
        )?;
        let value: Value = serde_json::from_str(&reply).unwrap_or(Value::Null);
        Ok(WireRestReply::deserialize(value)
            .unwrap_or_default()
            .html_url)
    }

    fn create_issue(
        &self,
        repo: &str,
        title: &str,
        body: &str,
        labels: &[String],
    ) -> anyhow::Result<CreatedIssue> {
        let reply = send(
            self.runner.as_ref(),
            "POST",
            format!("repos/{repo}/issues"),
            Some(&NewIssueBody {
                title,
                body,
                labels,
            }),
        )?;
        let value: Value = serde_json::from_str(&reply)?;
        let created = WireRestReply::deserialize(value).unwrap_or_default();
        Ok(CreatedIssue {
            number: created
                .number
                .ok_or_else(|| anyhow::anyhow!("GitHub answered without an issue number"))?,
            id: created
                .id
                .ok_or_else(|| anyhow::anyhow!("GitHub answered without an issue id"))?,
            url: created.html_url.unwrap_or_default(),
        })
    }

    fn add_sub_issue(&self, repo: &str, parent: u64, sub_issue_id: u64) -> anyhow::Result<()> {
        send(
            self.runner.as_ref(),
            "POST",
            format!("repos/{repo}/issues/{parent}/sub_issues"),
            Some(&SubIssueBody { sub_issue_id }),
        )?;
        Ok(())
    }

    fn sub_issues(&self, repo: &str, parent: u64) -> anyhow::Result<Vec<SubIssue>> {
        let path = format!("repos/{repo}/issues/{parent}/sub_issues?per_page=100");
        let Some(Value::Array(items)) = self.get_optional(&path)? else {
            return Ok(Vec::new());
        };
        Ok(items
            .iter()
            .filter_map(|item| {
                let item = issue_of(item);
                Some(SubIssue {
                    number: item.number?,
                    state: state_of(item.state.as_deref()),
                    labels: labels_of(item.labels),
                })
            })
            .collect())
    }

    fn close_issue(&self, repo: &str, number: u64) -> anyhow::Result<()> {
        send(
            self.runner.as_ref(),
            "PATCH",
            format!("repos/{repo}/issues/{number}"),
            Some(&CloseBody {
                state: "closed",
                state_reason: "completed",
            }),
        )?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/units/github_issues_tests.rs"]
mod tests;
