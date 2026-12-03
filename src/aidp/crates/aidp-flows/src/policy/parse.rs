//! Reads a policy file. Strict: an unknown key, a second YAML document or a bad value refuses
//! the whole file, so a typo never loosens a rule.

use super::condition::parse_condition;
use crate::models::constants::ai_reviewer::LEGACY_KEY_CLAUDE;
use crate::models::constants::policy::{
    AI_REVIEWER_KEYS, DECISION_VALUES, KEY_AI_REVIEW, KEY_AI_REVIEWER, KEY_CODE_REVIEW_CHECK,
    KEY_COUNT, KEY_DECISIONS, KEY_DIFF_CHECK, KEY_FROM, KEY_IF, KEY_LOCALS, KEY_LOGINS, KEY_MODE,
    KEY_NAME, KEY_NESTED, KEY_OVERRIDE, KEY_PATHS, KEY_PURPOSE, KEY_RULES, KEY_RUN, KEY_SEATS,
    KEY_USE, KEY_VERDICT, KEY_VERSION, LOCAL_REFERENCE_PREFIX, MAX_SEATS, MAX_SEAT_SETS,
    NEGATION_PREFIX, NESTED_VALUES, OVERRIDE_EFFECT_KEYS, OVERRIDE_KEYS, PATH_SEPARATOR,
    PEOPLE_HUMANS, POLICY_VERSION, RULE_EFFECT_KEYS, RULE_KEYS, RUN_VALUES, SEAT_SET_KEYS,
    TOP_LEVEL_KEYS, VERDICT_KEYS,
};
use crate::models::enums::{AiReviewVerdict, PolicyCondition, PolicyError, PolicyMode};
use crate::models::{
    AiReviewer, ApprovalPolicy, PolicyAccount, PolicyOverride, PolicyRule, PolicyVerdict, SeatSet,
};
use serde_yaml::{Mapping, Value};
use std::collections::BTreeMap;

const ROOT: &str = "policy";
const MAX_LOCAL_DEPTH: usize = 8;

fn invalid(at: &str, message: impl Into<String>) -> PolicyError {
    PolicyError::Invalid {
        at: at.to_string(),
        message: message.into(),
    }
}

fn mapping<'a>(value: &'a Value, at: &str) -> Result<&'a Mapping, PolicyError> {
    value
        .as_mapping()
        .ok_or_else(|| invalid(at, "a map is expected"))
}

fn check_keys(map: &Mapping, allowed: &[&str], at: &str) -> Result<(), PolicyError> {
    for key in map.keys() {
        let name = key
            .as_str()
            .ok_or_else(|| invalid(at, "keys are plain text"))?;
        if !allowed.contains(&name) {
            return Err(PolicyError::UnknownKey {
                at: at.to_string(),
                key: name.to_string(),
            });
        }
    }
    Ok(())
}

fn has_any(map: &Mapping, keys: &[&str]) -> bool {
    keys.iter().any(|key| map.contains_key(*key))
}

fn text(value: &Value, at: &str) -> Result<String, PolicyError> {
    value
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| invalid(at, "text is expected"))
}

fn text_list(value: &Value, at: &str) -> Result<Vec<String>, PolicyError> {
    match value {
        Value::String(single) => Ok(vec![single.clone()]),
        Value::Sequence(items) => items.iter().map(|item| text(item, at)).collect(),
        _ => Err(invalid(at, "a list of text is expected")),
    }
}

fn one_of(map: &Mapping, key: &str, allowed: &[&str], at: &str) -> Result<(), PolicyError> {
    match map.get(key) {
        Some(value) if !value.as_str().is_some_and(|found| allowed.contains(&found)) => Err(
            invalid(at, format!("`{key}` is one of {}", allowed.join(", "))),
        ),
        _ => Ok(()),
    }
}

fn mode(map: &Mapping, inherited: PolicyMode, at: &str) -> Result<PolicyMode, PolicyError> {
    match map.get(KEY_MODE) {
        None => Ok(inherited),
        Some(value) => value
            .as_str()
            .and_then(PolicyMode::parse)
            .ok_or_else(|| invalid(at, "`mode` is `enforce` or `observe`")),
    }
}

/// Replaces every `"@name"` value by the entry of `locals` it names, entries of entries included.
fn resolve(value: &Value, locals: &Mapping, depth: usize, at: &str) -> Result<Value, PolicyError> {
    if depth > MAX_LOCAL_DEPTH {
        return Err(invalid(at, "`locals` refer to each other in a circle"));
    }
    match value {
        Value::String(found) => match found.strip_prefix(LOCAL_REFERENCE_PREFIX) {
            Some(name) => locals
                .get(name)
                .ok_or_else(|| invalid(at, format!("`@{name}` is not in `locals`")))
                .and_then(|local| resolve(local, locals, depth + 1, at)),
            None => Ok(value.clone()),
        },
        Value::Sequence(items) => items
            .iter()
            .map(|item| resolve(item, locals, depth, at))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Sequence),
        Value::Mapping(map) => {
            let mut resolved = Mapping::new();
            for (key, item) in map {
                resolved.insert(key.clone(), resolve(item, locals, depth, at)?);
            }
            Ok(Value::Mapping(resolved))
        }
        other => Ok(other.clone()),
    }
}

/// Copies the maps named by `use` into the map; a key the map already has is kept.
fn apply_use(map: &Mapping, at: &str) -> Result<Mapping, PolicyError> {
    let mut merged = map.clone();
    let Some(used) = merged.remove(KEY_USE) else {
        return Ok(merged);
    };
    let entries = used
        .as_sequence()
        .ok_or_else(|| invalid(at, "`use` is a list of `\"@name\"`"))?;
    for entry in entries {
        for (key, value) in mapping(entry, at)? {
            if !merged.contains_key(key) {
                merged.insert(key.clone(), value.clone());
            }
        }
    }
    Ok(merged)
}

fn seat_set(value: &Value, at: &str) -> Result<SeatSet, PolicyError> {
    let map = mapping(value, at)?;
    check_keys(map, &SEAT_SET_KEYS, at)?;
    let count = map
        .get(KEY_COUNT)
        .and_then(Value::as_u64)
        .filter(|count| (1..=MAX_SEATS).contains(count))
        .ok_or_else(|| invalid(at, format!("`count` is a number from 1 to {MAX_SEATS}")))?;
    let from = map
        .get(KEY_FROM)
        .ok_or_else(|| PolicyError::Missing {
            at: at.to_string(),
            key: KEY_FROM.to_string(),
        })
        .and_then(|from| text_list(from, at))?;
    if from.iter().all(|item| item.starts_with(NEGATION_PREFIX)) {
        return Err(invalid(at, "`from` needs one entry with no `!`"));
    }
    Ok(SeatSet {
        count: count as u32,
        from,
    })
}

fn seats(value: &Value, at: &str) -> Result<Vec<SeatSet>, PolicyError> {
    match value {
        Value::Number(number) => match number.as_u64().filter(|count| *count <= MAX_SEATS) {
            Some(0) => Ok(Vec::new()),
            Some(count) => Ok(vec![SeatSet {
                count: count as u32,
                from: vec![PEOPLE_HUMANS.to_string()],
            }]),
            None => Err(invalid(
                at,
                format!("`seats` is a number from 0 to {MAX_SEATS}"),
            )),
        },
        Value::Sequence(sets) if sets.len() <= MAX_SEAT_SETS => {
            sets.iter().map(|set| seat_set(set, at)).collect()
        }
        _ => Err(invalid(
            at,
            format!("`seats` is a number or a list of up to {MAX_SEAT_SETS} sets"),
        )),
    }
}

fn verdict(value: &Value, at: &str) -> Result<PolicyVerdict, PolicyError> {
    let map = mapping(value, at)?;
    check_keys(map, &VERDICT_KEYS, at)?;
    let spelled: Vec<(&str, &Value)> = [KEY_AI_REVIEW, LEGACY_KEY_CLAUDE]
        .into_iter()
        .filter_map(|key| map.get(key).map(|found| (key, found)))
        .collect();
    if spelled.len() > 1 {
        return Err(invalid(
            at,
            format!("`{KEY_AI_REVIEW}` and `{LEGACY_KEY_CLAUDE}` are one key: write only one"),
        ));
    }
    let key = spelled.first().map_or(KEY_AI_REVIEW, |(key, _)| key);
    let ai_review = match spelled.first() {
        None => AiReviewVerdict::default(),
        Some((_, found)) => found
            .as_str()
            .and_then(AiReviewVerdict::parse)
            .ok_or_else(|| invalid(at, format!("`{key}` is `approves`, `comments` or `blocks`")))?,
    };
    let seats = match map.get(KEY_SEATS) {
        Some(_) if ai_review == AiReviewVerdict::Blocks => {
            return Err(invalid(
                at,
                format!("`{KEY_SEATS}` is refused beside `{key}: blocks`"),
            ));
        }
        Some(found) => seats(found, at)?,
        None => Vec::new(),
    };
    Ok(PolicyVerdict { ai_review, seats })
}

fn condition(value: &Value, at: &str) -> Result<PolicyCondition, PolicyError> {
    match value {
        Value::Bool(literal) => Ok(PolicyCondition::Literal(*literal)),
        Value::String(found) => parse_condition(found),
        _ => Err(invalid(
            at,
            "a condition is `true`, `false` or one quoted text",
        )),
    }
}

fn optional_verdict(map: &Mapping, at: &str) -> Result<Option<PolicyVerdict>, PolicyError> {
    map.get(KEY_VERDICT)
        .map(|found| verdict(found, &format!("{at}.{KEY_VERDICT}")))
        .transpose()
}

fn policy_override(value: &Value, at: &str) -> Result<PolicyOverride, PolicyError> {
    let map = apply_use(mapping(value, at)?, at)?;
    check_keys(&map, &OVERRIDE_KEYS, at)?;
    if !has_any(&map, &OVERRIDE_EFFECT_KEYS) {
        return Err(invalid(
            at,
            "an override needs one of verdict, reuse, findings",
        ));
    }
    let found = map.get(KEY_IF).ok_or_else(|| PolicyError::Missing {
        at: at.to_string(),
        key: KEY_IF.to_string(),
    })?;
    Ok(PolicyOverride {
        condition: condition(found, at)?,
        verdict: optional_verdict(&map, at)?,
    })
}

fn paths(map: &Mapping, at: &str) -> Result<Vec<String>, PolicyError> {
    let found = map.get(KEY_PATHS).ok_or_else(|| PolicyError::Missing {
        at: at.to_string(),
        key: KEY_PATHS.to_string(),
    })?;
    let patterns = text_list(found, at)?;
    if patterns
        .iter()
        .all(|pattern| pattern.starts_with(NEGATION_PREFIX))
    {
        return Err(invalid(at, "`paths` needs one pattern with no `!`"));
    }
    match patterns
        .iter()
        .find(|pattern| pattern.ends_with(PATH_SEPARATOR))
    {
        Some(folder) => Err(invalid(
            at,
            format!("`{folder}` is refused: write `{folder}**`"),
        )),
        None => Ok(patterns),
    }
}

fn rule(
    value: &Value,
    locals: &Mapping,
    file_mode: PolicyMode,
    at: &str,
) -> Result<PolicyRule, PolicyError> {
    let resolved = resolve(value, locals, 0, at)?;
    let map = apply_use(mapping(&resolved, at)?, at)?;
    check_keys(&map, &RULE_KEYS, at)?;
    one_of(&map, KEY_NESTED, &NESTED_VALUES, at)?;
    one_of(&map, KEY_RUN, &RUN_VALUES, at)?;
    if !has_any(&map, &RULE_EFFECT_KEYS) {
        return Err(invalid(
            at,
            "a rule needs one of verdict, advisory, findings, reuse",
        ));
    }
    let purpose = map
        .get(KEY_PURPOSE)
        .ok_or_else(|| PolicyError::Missing {
            at: at.to_string(),
            key: KEY_PURPOSE.to_string(),
        })
        .and_then(|found| text(found, at))?;
    let overrides = match map.get(KEY_OVERRIDE) {
        None => Vec::new(),
        Some(found) => found
            .as_sequence()
            .ok_or_else(|| invalid(at, "`override` is a list"))?
            .iter()
            .enumerate()
            .map(|(index, entry)| policy_override(entry, &format!("{at}.{KEY_OVERRIDE}[{index}]")))
            .collect::<Result<_, _>>()?,
    };
    Ok(PolicyRule {
        purpose,
        paths: paths(&map, at)?,
        condition: map
            .get(KEY_IF)
            .map_or(Ok(PolicyCondition::Literal(true)), |found| {
                condition(found, at)
            })?,
        verdict: optional_verdict(&map, at)?,
        overrides,
        mode: mode(&map, file_mode, at)?,
    })
}

fn reviewer_text(
    map: &Mapping,
    key: &str,
    default: String,
    at: &str,
) -> Result<String, PolicyError> {
    let Some(found) = map.get(key) else {
        return Ok(default);
    };
    let value = text(found, &format!("{at}.{key}"))?.trim().to_string();
    if value.is_empty() {
        return Err(invalid(&format!("{at}.{key}"), "text is not empty"));
    }
    Ok(value)
}

/// Reads the optional `ai_reviewer` block: logins normalised like accounts and deduplicated.
fn ai_reviewer(map: &Mapping) -> Result<AiReviewer, PolicyError> {
    let Some(found) = map.get(KEY_AI_REVIEWER) else {
        return Ok(AiReviewer::default());
    };
    let block = mapping(found, KEY_AI_REVIEWER)?;
    check_keys(block, &AI_REVIEWER_KEYS, KEY_AI_REVIEWER)?;
    let at = format!("{KEY_AI_REVIEWER}.{KEY_LOGINS}");
    let raw = block.get(KEY_LOGINS).ok_or_else(|| PolicyError::Missing {
        at: KEY_AI_REVIEWER.to_string(),
        key: KEY_LOGINS.to_string(),
    })?;
    let mut logins: Vec<String> = Vec::new();
    for item in text_list(raw, &at)? {
        let login = PolicyAccount::new(&item, false).login;
        if login.is_empty() {
            return Err(invalid(&at, "a login is not empty"));
        }
        if !logins
            .iter()
            .any(|known| known.eq_ignore_ascii_case(&login))
        {
            logins.push(login);
        }
    }
    if logins.is_empty() {
        return Err(invalid(&at, "at least one login is needed"));
    }
    let defaults = AiReviewer::default();
    Ok(AiReviewer {
        logins,
        name: reviewer_text(block, KEY_NAME, defaults.name, KEY_AI_REVIEWER)?,
        code_review_check: reviewer_text(
            block,
            KEY_CODE_REVIEW_CHECK,
            defaults.code_review_check,
            KEY_AI_REVIEWER,
        )?,
        diff_check: reviewer_text(block, KEY_DIFF_CHECK, defaults.diff_check, KEY_AI_REVIEWER)?,
    })
}

/// Reads the optional `decisions` table: every value is one of [`DECISION_VALUES`].
fn decisions(map: &Mapping) -> Result<BTreeMap<String, String>, PolicyError> {
    let Some(found) = map.get(KEY_DECISIONS) else {
        return Ok(BTreeMap::new());
    };
    mapping(found, KEY_DECISIONS)?
        .iter()
        .map(|(cell, action)| {
            let cell = cell
                .as_str()
                .ok_or_else(|| invalid(KEY_DECISIONS, "keys are plain text"))?;
            let at = format!("{KEY_DECISIONS}.{cell}");
            match action.as_str() {
                Some(value) if DECISION_VALUES.contains(&value) => {
                    Ok((cell.to_string(), value.to_string()))
                }
                _ => Err(invalid(
                    &at,
                    format!("the value is one of {}", DECISION_VALUES.join(", ")),
                )),
            }
        })
        .collect()
}

/// Parses the text of a policy file, or says why the file is refused.
pub fn parse_policy(text: &str) -> Result<ApprovalPolicy, PolicyError> {
    let document: Value =
        serde_yaml::from_str(text).map_err(|error| PolicyError::Yaml(error.to_string()))?;
    let map = mapping(&document, ROOT)?;
    check_keys(map, &TOP_LEVEL_KEYS, ROOT)?;
    if map.get(KEY_VERSION).and_then(Value::as_u64) != Some(POLICY_VERSION) {
        return Err(invalid(ROOT, format!("`version` is {POLICY_VERSION}")));
    }
    one_of(map, KEY_NESTED, &NESTED_VALUES, ROOT)?;
    one_of(map, KEY_RUN, &RUN_VALUES, ROOT)?;
    let file_mode = mode(map, PolicyMode::default(), ROOT)?;
    let reviewer = ai_reviewer(map)?;
    let decisions = decisions(map)?;
    let empty = Mapping::new();
    let locals = match map.get(KEY_LOCALS) {
        Some(found) => mapping(found, KEY_LOCALS)?,
        None => &empty,
    };
    let rules = map
        .get(KEY_RULES)
        .and_then(Value::as_sequence)
        .filter(|rules| !rules.is_empty())
        .ok_or_else(|| PolicyError::Missing {
            at: ROOT.to_string(),
            key: KEY_RULES.to_string(),
        })?
        .iter()
        .enumerate()
        .map(|(index, entry)| rule(entry, locals, file_mode, &format!("{KEY_RULES}[{index}]")))
        .collect::<Result<_, _>>()?;
    Ok(ApprovalPolicy {
        mode: file_mode,
        rules,
        reviewer,
        decisions,
    })
}

#[cfg(test)]
#[path = "../../tests/unit/policy_parse_tests.rs"]
mod tests;
