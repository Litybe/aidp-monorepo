//! Conditions of a policy (`if`): facts of the pull request and classifier answers compared
//! with `=`, `!=`, `<`, `<=`, `>`, `>=`, joined by `AND` and `OR`.

use super::glob::matches_pattern;
use super::people::item_names;
use crate::models::constants::policy::{
    DIFF_VALUES, FACT_PR_APPROVED_BY, FACT_PR_AUTHORS, FACT_PR_BASE, FACT_PR_DIFF_LINES,
    FACT_PR_FILES_ADDED, FACT_PR_FILES_CHANGED, FACT_PR_FILES_REMOVED, FACT_PR_OPENED_BY,
    FACT_RULE_FILES_ADDED, FACT_RULE_FILES_CHANGED, FACT_RULE_FILES_REMOVED, KEYWORD_ALL,
    KEYWORD_AND, KEYWORD_ANY, KEYWORD_FALSE, KEYWORD_OR, KEYWORD_TRUE, MAX_PARENTHESES_DEPTH,
    VALUE_EMPTY,
};
use crate::models::enums::{CompareOp, ConditionAnswer, PolicyCondition, PolicyError, Quantifier};
use crate::models::{AiReviewer, FileCounts, PolicyAccount, PullRequestFacts};
use std::cmp::Ordering;

const OPEN: &str = "(";
const CLOSE: &str = ")";
const NUMBER_FACTS: [&str; 7] = [
    FACT_PR_FILES_CHANGED,
    FACT_PR_FILES_ADDED,
    FACT_PR_FILES_REMOVED,
    FACT_PR_DIFF_LINES,
    FACT_RULE_FILES_CHANGED,
    FACT_RULE_FILES_ADDED,
    FACT_RULE_FILES_REMOVED,
];
const LIST_FACTS: [&str; 2] = [FACT_PR_AUTHORS, FACT_PR_APPROVED_BY];

fn failure(text: &str, message: impl Into<String>) -> PolicyError {
    PolicyError::Condition {
        text: text.to_string(),
        message: message.into(),
    }
}

fn operator(token: &str) -> Option<CompareOp> {
    match token {
        "=" => Some(CompareOp::Eq),
        "!=" => Some(CompareOp::Ne),
        "<" => Some(CompareOp::Lt),
        "<=" => Some(CompareOp::Le),
        ">" => Some(CompareOp::Gt),
        ">=" => Some(CompareOp::Ge),
        _ => None,
    }
}

/// True when the character at `index` cannot belong to a bare word.
fn ends_word(chars: &[char], index: usize) -> bool {
    let current = chars[index];
    current.is_whitespace()
        || matches!(current, '(' | ')' | '<' | '>' | '=')
        || (current == '!' && chars.get(index + 1) == Some(&'='))
}

fn lex(text: &str) -> Result<Vec<String>, PolicyError> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let current = chars[index];
        let next = chars.get(index + 1).copied();
        if current.is_whitespace() {
            index += 1;
        } else if current == '(' || current == ')' {
            tokens.push(current.to_string());
            index += 1;
        } else if matches!(current, '<' | '>' | '!') && next == Some('=') {
            tokens.push(format!("{current}="));
            index += 2;
        } else if matches!(current, '<' | '>' | '=') {
            tokens.push(current.to_string());
            index += 1;
        } else if current == '\'' {
            let end = chars[index + 1..]
                .iter()
                .position(|&ch| ch == '\'')
                .ok_or_else(|| failure(text, "unterminated quote"))?;
            tokens.push(chars[index + 1..index + 1 + end].iter().collect());
            index += end + 2;
        } else {
            let start = index;
            while index < chars.len() && !ends_word(&chars, index) {
                index += 1;
            }
            tokens.push(chars[start..index].iter().collect());
        }
    }
    Ok(tokens)
}

struct Parser<'a> {
    text: &'a str,
    tokens: Vec<String>,
    position: usize,
    depth: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&str> {
        self.tokens.get(self.position).map(String::as_str)
    }

    fn take(&mut self, what: &str) -> Result<String, PolicyError> {
        let token = self
            .tokens
            .get(self.position)
            .cloned()
            .ok_or_else(|| failure(self.text, format!("{what} expected")))?;
        self.position += 1;
        Ok(token)
    }

    fn either(&mut self) -> Result<PolicyCondition, PolicyError> {
        let mut left = self.both()?;
        while self.peek() == Some(KEYWORD_OR) {
            self.position += 1;
            left = PolicyCondition::Or(Box::new(left), Box::new(self.both()?));
        }
        Ok(left)
    }

    fn both(&mut self) -> Result<PolicyCondition, PolicyError> {
        let mut left = self.atom()?;
        while self.peek() == Some(KEYWORD_AND) {
            self.position += 1;
            left = PolicyCondition::And(Box::new(left), Box::new(self.atom()?));
        }
        Ok(left)
    }

    fn atom(&mut self) -> Result<PolicyCondition, PolicyError> {
        match self.peek() {
            Some(OPEN) => {
                self.position += 1;
                self.depth += 1;
                if self.depth > MAX_PARENTHESES_DEPTH {
                    return Err(failure(self.text, "too many levels of parentheses"));
                }
                let inner = self.either()?;
                if self.take("`)`")? != CLOSE {
                    return Err(failure(self.text, "`)` expected"));
                }
                self.depth -= 1;
                Ok(inner)
            }
            Some(KEYWORD_TRUE) => {
                self.position += 1;
                Ok(PolicyCondition::Literal(true))
            }
            Some(KEYWORD_FALSE) => {
                self.position += 1;
                Ok(PolicyCondition::Literal(false))
            }
            _ => self.comparison(),
        }
    }

    fn comparison(&mut self) -> Result<PolicyCondition, PolicyError> {
        let quantifier = match self.peek() {
            Some(KEYWORD_ANY) => Some(Quantifier::Any),
            Some(KEYWORD_ALL) => Some(Quantifier::All),
            _ => None,
        };
        if quantifier.is_some() {
            self.position += 1;
        }
        let left = self.take("a fact or classifier name")?;
        let op_token = self.take("an operator")?;
        let op = operator(&op_token)
            .ok_or_else(|| failure(self.text, format!("`{op_token}` is not an operator")))?;
        let right = self.take("a value")?;
        if operator(&left).is_some() || [OPEN, CLOSE].contains(&left.as_str()) {
            return Err(failure(self.text, format!("`{left}` is not a name")));
        }
        let is_list = LIST_FACTS.contains(&left.as_str());
        let ordered = !matches!(op, CompareOp::Eq | CompareOp::Ne);
        if quantifier.is_some() && !is_list {
            return Err(failure(
                self.text,
                format!("ANY and ALL only read a list, not `{left}`"),
            ));
        }
        if is_list && quantifier.is_none() && right != VALUE_EMPTY {
            return Err(failure(
                self.text,
                format!("write ANY or ALL before `{left}`"),
            ));
        }
        if ordered && (is_list || left == FACT_PR_BASE || left == FACT_PR_OPENED_BY) {
            return Err(failure(
                self.text,
                format!("`{left}` only takes `=` and `!=`"),
            ));
        }
        if NUMBER_FACTS.contains(&left.as_str())
            && !NUMBER_FACTS.contains(&right.as_str())
            && right.parse::<f64>().is_err()
        {
            return Err(failure(
                self.text,
                format!("`{left}` compares to a number, not `{right}`"),
            ));
        }
        Ok(PolicyCondition::Compare {
            quantifier,
            left,
            op,
            right,
        })
    }
}

/// Parses the text of a condition.
pub fn parse_condition(text: &str) -> Result<PolicyCondition, PolicyError> {
    let tokens = lex(text)?;
    if tokens.is_empty() {
        return Err(failure(text, "empty condition"));
    }
    let mut parser = Parser {
        text,
        tokens,
        position: 0,
        depth: 0,
    };
    let condition = parser.either()?;
    match parser.peek() {
        Some(extra) => Err(failure(text, format!("unexpected `{extra}`"))),
        None => Ok(condition),
    }
}

/// What a condition is answered against: the pull request and the files its rule matches.
pub(crate) struct ConditionScope<'a> {
    pub facts: &'a PullRequestFacts,
    pub reviewer: &'a AiReviewer,
    pub pull_request: FileCounts,
    pub rule: FileCounts,
}

impl ConditionScope<'_> {
    fn number(&self, name: &str) -> Option<f64> {
        let value = match name {
            FACT_PR_FILES_CHANGED => self.pull_request.changed,
            FACT_PR_FILES_ADDED => self.pull_request.added,
            FACT_PR_FILES_REMOVED => self.pull_request.removed,
            FACT_PR_DIFF_LINES => self.facts.diff_lines,
            FACT_RULE_FILES_CHANGED => self.rule.changed,
            FACT_RULE_FILES_ADDED => self.rule.added,
            FACT_RULE_FILES_REMOVED => self.rule.removed,
            _ => return None,
        };
        Some(value as f64)
    }

    fn accounts(
        &self,
        quantifier: Option<Quantifier>,
        list: &[PolicyAccount],
        right: &str,
    ) -> bool {
        if right == VALUE_EMPTY {
            return list.is_empty();
        }
        let names = |account: &PolicyAccount| item_names(right, account, self.facts, self.reviewer);
        match quantifier {
            Some(Quantifier::All) => !list.is_empty() && list.iter().all(names),
            _ => list.iter().any(names),
        }
    }

    fn classifier(&self, name: &str, op: CompareOp, right: &str) -> ConditionAnswer {
        let Some(answer) = self.facts.classifiers.get(name) else {
            return ConditionAnswer::NoResult;
        };
        let ordering = match (answer.parse::<f64>(), right.parse::<f64>()) {
            (Ok(left_number), Ok(right_number)) => left_number.partial_cmp(&right_number),
            _ if matches!(op, CompareOp::Eq | CompareOp::Ne) => Some(if answer == right {
                Ordering::Equal
            } else {
                Ordering::Less
            }),
            _ if name == self.reviewer.diff_check => {
                let rank = |value: &str| DIFF_VALUES.iter().position(|known| *known == value);
                rank(answer)
                    .zip(rank(right))
                    .map(|(left_rank, right_rank)| left_rank.cmp(&right_rank))
            }
            _ => None,
        };
        ordering.map_or(ConditionAnswer::NoResult, |found| {
            ConditionAnswer::from_bool(op.holds(found))
        })
    }

    fn compare(
        &self,
        quantifier: Option<Quantifier>,
        left: &str,
        op: CompareOp,
        right: &str,
    ) -> ConditionAnswer {
        let equality = |equal: bool| ConditionAnswer::from_bool(equal == (op == CompareOp::Eq));
        if NUMBER_FACTS.contains(&left) {
            let expected = self.number(right).or_else(|| right.parse::<f64>().ok());
            let ordering = self
                .number(left)
                .zip(expected)
                .and_then(|(value, wanted)| value.partial_cmp(&wanted));
            return ConditionAnswer::from_bool(ordering.is_some_and(|found| op.holds(found)));
        }
        match left {
            FACT_PR_BASE => equality(matches_pattern(right, &self.facts.base)),
            FACT_PR_OPENED_BY => equality(item_names(
                right,
                &self.facts.opened_by,
                self.facts,
                self.reviewer,
            )),
            FACT_PR_AUTHORS => equality(self.accounts(quantifier, &self.facts.authors, right)),
            FACT_PR_APPROVED_BY => {
                equality(self.accounts(quantifier, &self.facts.approved_by, right))
            }
            _ => self.classifier(left, op, right),
        }
    }

    /// Answers the condition; a classifier with no result leaves it unanswered.
    pub(crate) fn answer(&self, condition: &PolicyCondition) -> ConditionAnswer {
        match condition {
            PolicyCondition::Literal(value) => ConditionAnswer::from_bool(*value),
            PolicyCondition::Compare {
                quantifier,
                left,
                op,
                right,
            } => self.compare(*quantifier, left, *op, right),
            PolicyCondition::And(left, right) => self.answer(left).and(self.answer(right)),
            PolicyCondition::Or(left, right) => self.answer(left).or(self.answer(right)),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/policy_condition_tests.rs"]
mod tests;
