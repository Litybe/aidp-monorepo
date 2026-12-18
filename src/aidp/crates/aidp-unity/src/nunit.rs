//! Pure parser of an NUnit3 result file: counts and the full names of the failed test cases.

use crate::models::constants::nunit::*;
use crate::models::NunitReport;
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
        let attributes: HashMap<&str, &str> = attribute_regex()
            .captures_iter(&case[1])
            .map(|attribute| {
                let (_, [name, value]) = attribute.extract();
                (name, value)
            })
            .collect();
        report.total += 1;
        match attributes.get(ATTRIBUTE_RESULT).copied() {
            Some(RESULT_PASSED) => report.passed += 1,
            Some(RESULT_SKIPPED) => report.skipped += 1,
            Some(RESULT_FAILED) => {
                let name = attributes
                    .get(ATTRIBUTE_FULL_NAME)
                    .or_else(|| attributes.get(ATTRIBUTE_NAME))
                    .copied()
                    .unwrap_or_default();
                report.failed.push(unescape_xml(name));
            }
            _ => {}
        }
    }
    report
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
        ENTITY_LT => Some('<'),
        ENTITY_GT => Some('>'),
        ENTITY_AMP => Some('&'),
        ENTITY_QUOT => Some('"'),
        ENTITY_APOS => Some('\''),
        _ => {
            let digits = entity.strip_prefix(ENTITY_NUMERIC_PREFIX)?;
            let code = match digits.strip_prefix(ENTITY_HEX_PREFIX) {
                Some(hex) => u32::from_str_radix(hex, HEX_RADIX).ok()?,
                None => u32::from_str_radix(digits, DECIMAL_RADIX).ok()?,
            };
            char::from_u32(code)
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/nunit_tests.rs"]
mod tests;
