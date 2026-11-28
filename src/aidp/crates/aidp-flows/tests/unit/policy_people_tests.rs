use super::*;
use crate::models::constants::ai_reviewer::DEFAULT_REVIEWER_LOGIN;

const AUTHOR: &str = "ana-acme";
const REVIEWER: &str = "ben-acme";
const BOT: &str = "dependabot";

fn facts() -> PullRequestFacts {
    PullRequestFacts {
        authors: vec![PolicyAccount::new(AUTHOR, false)],
        opened_by: PolicyAccount::new(AUTHOR, false),
        ..PullRequestFacts::default()
    }
}

fn list(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

#[test]
fn humans_admit_people_and_never_bots_or_claude() {
    let humans = list(&[PEOPLE_HUMANS]);
    assert!(admits(
        &humans,
        &PolicyAccount::new(AUTHOR, false),
        &facts(),
        &AiReviewer::default()
    ));
    assert!(!admits(
        &humans,
        &PolicyAccount::new(BOT, true),
        &facts(),
        &AiReviewer::default()
    ));
    assert!(!admits(
        &humans,
        &PolicyAccount::new(DEFAULT_REVIEWER_LOGIN, false),
        &facts(),
        &AiReviewer::default()
    ));
}

#[test]
fn a_bot_suffix_marks_a_bot_and_is_dropped() {
    let account = PolicyAccount::new("dependabot[bot]", false);
    assert!(account.bot);
    assert!(admits(
        &list(&["bot:dependabot"]),
        &account,
        &facts(),
        &AiReviewer::default()
    ));
    assert!(admits(
        &list(&[PEOPLE_BOTS]),
        &account,
        &facts(),
        &AiReviewer::default()
    ));
    assert!(!admits(
        &list(&["bot:renovate"]),
        &account,
        &facts(),
        &AiReviewer::default()
    ));
}

#[test]
fn bot_claude_names_claude_apps_only() {
    let claude_bot = PolicyAccount::new("claude[bot]", false);
    assert!(admits(
        &list(&["bot:claude"]),
        &claude_bot,
        &facts(),
        &AiReviewer::default()
    ));
    assert!(!admits(
        &list(&["bot:claude"]),
        &PolicyAccount::new(DEFAULT_REVIEWER_LOGIN, false),
        &facts(),
        &AiReviewer::default()
    ));
}

#[test]
fn an_exclusion_takes_the_author_away() {
    let outsiders = list(&[PEOPLE_HUMANS, "!pr/authors"]);
    assert!(!admits(
        &outsiders,
        &PolicyAccount::new(AUTHOR, false),
        &facts(),
        &AiReviewer::default()
    ));
    assert!(admits(
        &outsiders,
        &PolicyAccount::new(REVIEWER, false),
        &facts(),
        &AiReviewer::default()
    ));
}

#[test]
fn a_login_is_read_without_case_and_a_team_names_nobody() {
    assert!(admits(
        &list(&["Ana-Acme"]),
        &PolicyAccount::new(AUTHOR, false),
        &facts(),
        &AiReviewer::default()
    ));
    assert!(!admits(
        &list(&["acme/payments"]),
        &PolicyAccount::new(AUTHOR, false),
        &facts(),
        &AiReviewer::default()
    ));
    assert!(!admits(
        &list(&[PEOPLE_NOBODY]),
        &PolicyAccount::new(AUTHOR, false),
        &facts(),
        &AiReviewer::default()
    ));
    assert!(admits(
        &list(&[PEOPLE_EVERYONE]),
        &PolicyAccount::new(BOT, true),
        &facts(),
        &AiReviewer::default()
    ));
}

#[test]
fn the_reviewer_login_is_read_without_case() {
    let humans = list(&[PEOPLE_HUMANS]);
    assert!(!admits(
        &humans,
        &PolicyAccount::new("CLAUDE", false),
        &facts(),
        &AiReviewer::default()
    ));
    assert!(admits(
        &list(&["bot:Claude"]),
        &PolicyAccount::new("Claude[bot]", false),
        &facts(),
        &AiReviewer::default()
    ));
    assert!(!admits(
        &list(&["bot:claude"]),
        &PolicyAccount::new("claude", false),
        &facts(),
        &AiReviewer::default()
    ));
    assert!(admits(
        &humans,
        &PolicyAccount::new("claude-fan", false),
        &facts(),
        &AiReviewer::default()
    ));
}

fn gamma() -> AiReviewer {
    AiReviewer {
        logins: vec!["gamma-bot".to_string()],
        ..AiReviewer::default()
    }
}

#[test]
fn bot_login_names_the_reviewer_only_for_a_configured_login() {
    let gamma_app = PolicyAccount::new("gamma-bot[bot]", false);
    let claude_app = PolicyAccount::new("claude[bot]", false);
    let reviewer = gamma();
    assert!(admits(
        &list(&["bot:gamma-bot"]),
        &gamma_app,
        &facts(),
        &reviewer
    ));
    assert!(!admits(
        &list(&["bot:claude"]),
        &gamma_app,
        &facts(),
        &reviewer
    ));
    assert!(admits(
        &list(&["bot:claude"]),
        &claude_app,
        &facts(),
        &reviewer
    ));
    assert!(!admits(
        &list(&[PEOPLE_HUMANS]),
        &PolicyAccount::new("gamma-bot", false),
        &facts(),
        &reviewer
    ));
}
