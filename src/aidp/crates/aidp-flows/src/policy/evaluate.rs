//! Decides what a policy says of a pull request. The strictest verdict of the rules that apply
//! wins, every seat has to be filled, and the AI reviewer approves only when every changed file is covered.

use super::condition::ConditionScope;
use super::glob::matches_any;
use super::people::admits;
use crate::models::constants::ai_reviewer::LEGACY_PROTECTED_PATTERNS;
use crate::models::constants::policy::{
    NOTE_CONDITION_FALSE, NOTE_NO_FILE, NOTE_NO_RESULT, NOTE_NO_VERDICT, PROTECTED_PATTERNS,
    TITLE_BLOCKED, TITLE_NO_RESULT, TITLE_OBSERVE_PREFIX, TITLE_WAITING,
};
use crate::models::enums::{AiReviewVerdict, ConditionAnswer, PolicyCheck, PolicyMode};
use crate::models::{
    AiReviewer, ApprovalPolicy, ChangedFile, FileCounts, PolicyDecision, PolicyRule, PolicyVerdict,
    PullRequestFacts, RuleOutcome, SeatOutcome, SeatSet,
};
use std::collections::BTreeSet;

/// Accounts filling a seat set: the approvers it admits, plus one author it admits, who needs
/// no approval of their own pull request.
fn filled(set: &SeatSet, facts: &PullRequestFacts, reviewer: &AiReviewer) -> u32 {
    let mut fillers: BTreeSet<String> = facts
        .approved_by
        .iter()
        .filter(|account| admits(&set.from, account, facts, reviewer))
        .map(|account| account.login.to_ascii_lowercase())
        .collect();
    let author = facts
        .authors
        .iter()
        .filter(|account| admits(&set.from, account, facts, reviewer))
        .map(|account| account.login.to_ascii_lowercase())
        .find(|login| !fillers.contains(login));
    fillers.extend(author);
    (fillers.len() as u32).min(set.count)
}

/// The verdict a rule gives: its first override whose condition holds, else its own. An
/// override that cannot be answered stops the reading there.
fn effective_verdict<'a>(
    rule: &'a PolicyRule,
    scope: &ConditionScope,
) -> Option<&'a PolicyVerdict> {
    for candidate in &rule.overrides {
        match scope.answer(&candidate.condition) {
            ConditionAnswer::True => return candidate.verdict.as_ref().or(rule.verdict.as_ref()),
            ConditionAnswer::NoResult => break,
            ConditionAnswer::False => {}
        }
    }
    rule.verdict.as_ref()
}

fn outcome(
    rule: &PolicyRule,
    files: usize,
    ai_review: Option<AiReviewVerdict>,
    note: Option<&str>,
) -> RuleOutcome {
    RuleOutcome {
        purpose: rule.purpose.clone(),
        files,
        applied: ai_review.is_some(),
        ai_review,
        note: note.map(str::to_string),
    }
}

fn title(
    reviewer: &AiReviewer,
    check: PolicyCheck,
    ai_reviewer_approves: bool,
    no_result: bool,
    seats: &[SeatOutcome],
) -> String {
    match check {
        PolicyCheck::Fail if no_result => TITLE_NO_RESULT.to_string(),
        PolicyCheck::Fail => TITLE_BLOCKED.to_string(),
        PolicyCheck::Waiting => {
            let wanted: u32 = seats.iter().map(|seat| seat.count).sum();
            let found: u32 = seats.iter().map(|seat| seat.filled).sum();
            format!("{TITLE_WAITING} ({found}/{wanted})")
        }
        PolicyCheck::Pass if ai_reviewer_approves => reviewer.approved_title(),
        PolicyCheck::Pass => reviewer.passed_title(),
    }
}

/// Evaluates the policy against the facts of one pull request.
pub fn evaluate(
    policy: &ApprovalPolicy,
    facts: &PullRequestFacts,
    reviewer: &AiReviewer,
) -> PolicyDecision {
    let pull_request = FileCounts::of(facts.files.iter());
    let mut rules = Vec::new();
    let mut seats = Vec::new();
    let mut covered: BTreeSet<&str> = BTreeSet::new();
    let mut strictest: Option<AiReviewVerdict> = None;
    let mut no_result = false;
    let mut observed = policy.mode == PolicyMode::Observe;
    for rule in &policy.rules {
        let matched: Vec<&ChangedFile> = facts
            .files
            .iter()
            .filter(|file| matches_any(&rule.paths, &file.path))
            .collect();
        if matched.is_empty() {
            rules.push(outcome(rule, 0, None, Some(NOTE_NO_FILE)));
            continue;
        }
        let scope = ConditionScope {
            facts,
            reviewer,
            pull_request,
            rule: FileCounts::of(matched.iter().copied()),
        };
        let verdict = match scope.answer(&rule.condition) {
            ConditionAnswer::False => {
                rules.push(outcome(
                    rule,
                    matched.len(),
                    None,
                    Some(NOTE_CONDITION_FALSE),
                ));
                continue;
            }
            ConditionAnswer::NoResult => {
                no_result = true;
                observed |= rule.mode == PolicyMode::Observe;
                rules.push(outcome(rule, matched.len(), None, Some(NOTE_NO_RESULT)));
                continue;
            }
            ConditionAnswer::True => effective_verdict(rule, &scope),
        };
        let Some(verdict) = verdict else {
            rules.push(outcome(rule, matched.len(), None, Some(NOTE_NO_VERDICT)));
            continue;
        };
        observed |= rule.mode == PolicyMode::Observe;
        covered.extend(matched.iter().map(|file| file.path.as_str()));
        strictest = strictest.max(Some(verdict.ai_review));
        seats.extend(verdict.seats.iter().map(|set| SeatOutcome {
            count: set.count,
            from: set.from.clone(),
            filled: filled(set, facts, reviewer),
        }));
        rules.push(outcome(rule, matched.len(), Some(verdict.ai_review), None));
    }
    let paths = || facts.files.iter().map(|file| file.path.as_str());
    let uncovered: Vec<String> = paths()
        .filter(|path| !covered.contains(path))
        .map(str::to_string)
        .collect();
    let protected_patterns: Vec<String> = PROTECTED_PATTERNS
        .iter()
        .chain(LEGACY_PROTECTED_PATTERNS.iter())
        .map(|pattern| pattern.to_string())
        .collect();
    let protected: Vec<String> = paths()
        .filter(|path| matches_any(&protected_patterns, path))
        .map(str::to_string)
        .collect();
    let check = if no_result || strictest == Some(AiReviewVerdict::Blocks) {
        PolicyCheck::Fail
    } else if seats.iter().any(|seat| seat.filled < seat.count) {
        PolicyCheck::Waiting
    } else {
        PolicyCheck::Pass
    };
    let ai_reviewer_approves = check == PolicyCheck::Pass
        && strictest == Some(AiReviewVerdict::Approves)
        && uncovered.is_empty()
        && protected.is_empty();
    let mode = if observed {
        PolicyMode::Observe
    } else {
        PolicyMode::Enforce
    };
    let plain_title = title(reviewer, check, ai_reviewer_approves, no_result, &seats);
    PolicyDecision {
        mode,
        check,
        ai_reviewer_approves,
        auto_merge: ai_reviewer_approves && mode == PolicyMode::Enforce,
        title: match mode {
            PolicyMode::Observe => format!("{TITLE_OBSERVE_PREFIX}{plain_title}"),
            PolicyMode::Enforce => plain_title,
        },
        rules,
        seats,
        uncovered,
        protected,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/policy_evaluate_tests.rs"]
mod tests;
