//! Pure parser of an NUnit3 result file: counts and the full names of the failed test cases.

use crate::models::constants::nunit::*;
use crate::models::enums::NunitResult;
use crate::models::{NunitCase, NunitReport};
use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;

fn test_case_regex() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    CELL.get_or_init(|| Regex::new(TEST_CASE_PATTERN).expect("static test-case pattern"))
}

fn attribute_regex() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    CELL.get_or_init(|| Regex::new(ATTRIBUTE_PATTERN).expect("static attribute pattern"))
}

/// Counts every `test-case` and lists the unescaped `fullname` of each one that failed.
pub fn parse_nunit(xml: &str) -> NunitReport {
    let mut report = NunitReport::default();
    for case in test_case_regex().captures_iter(xml) {
        let attributes = attributes_of(&case[1]);
        report.total += 1;
        match attributes
            .get(ATTRIBUTE_RESULT)
            .copied()
            .map(NunitResult::from)
        {
            Some(NunitResult::Passed) => report.passed += 1,
            Some(NunitResult::Skipped) => report.skipped += 1,
            Some(NunitResult::Failed) => report.failed.push(full_name_of(&attributes)),
            _ => {}
        }
    }
    report
}

/// Every `test-case` with its unescaped `fullname`, result and failure message.
pub fn parse_nunit_cases(xml: &str) -> Vec<NunitCase> {
    test_case_regex()
        .captures_iter(xml)
        .map(|case| {
            let attributes = attributes_of(&case[1]);
            let end = case.get(0).map_or(xml.len(), |tag| tag.end());
            let body = if case[0].ends_with(SELF_CLOSING_TAG_END) {
                ""
            } else {
                xml[end..].split(TEST_CASE_END).next().unwrap_or_default()
            };
            NunitCase {
                full_name: full_name_of(&attributes),
                result: NunitResult::from(
                    attributes
                        .get(ATTRIBUTE_RESULT)
                        .copied()
                        .unwrap_or_default(),
                ),
                message: failure_message(body),
            }
        })
        .collect()
}

fn attributes_of(tag: &str) -> HashMap<&str, &str> {
    attribute_regex()
        .captures_iter(tag)
        .map(|attribute| {
            let (_, [name, value]) = attribute.extract();
            (name, value)
        })
        .collect()
}

fn full_name_of(attributes: &HashMap<&str, &str>) -> String {
    let name = attributes
        .get(ATTRIBUTE_FULL_NAME)
        .or_else(|| attributes.get(ATTRIBUTE_NAME))
        .copied()
        .unwrap_or_default();
    unescape_xml(name)
}

fn failure_message(body: &str) -> Option<String> {
    let (_, failure) = body.split_once(FAILURE_START)?;
    let (_, message) = failure.split_once(MESSAGE_START)?;
    match message.trim_start().strip_prefix(CDATA_START) {
        Some(data) => data.split_once(CDATA_END).map(|(text, _)| text.to_string()),
        None => message
            .split_once(MESSAGE_END)
            .map(|(text, _)| unescape_xml(text)),
    }
}

/// Replaces the five XML entities and the numeric references; anything else stays as written.
pub fn unescape_xml(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(ENTITY_START) {
        output.push_str(&rest[..start]);
        let tail = &rest[start + ENTITY_START.len_utf8()..];
        let decoded = tail
            .find(ENTITY_END)
            .filter(|end| *end <= ENTITY_MAX_LENGTH)
            .and_then(|end| decode_entity(&tail[..end]).map(|character| (character, end)));
        match decoded {
            Some((character, end)) => {
                output.push(character);
                rest = &tail[end + ENTITY_END.len_utf8()..];
            }
            None => {
                output.push(ENTITY_START);
                rest = tail;
            }
        }
    }
    output.push_str(rest);
    output
}

fn decode_entity(entity: &str) -> Option<char> {
    match entity {
        "lt" => Some('<'),
        "gt" => Some('>'),
        "amp" => Some('&'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let digits = entity.strip_prefix('#')?;
            let code = match digits.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => digits.parse().ok()?,
            };
            char::from_u32(code)
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/nunit_tests.rs"]
mod tests;
