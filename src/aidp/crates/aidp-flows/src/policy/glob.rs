//! Path patterns of a policy: `*`, `?`, `[ab]`, `{a,b}` inside one folder, `**` across folders.

use crate::models::constants::policy::{GLOB_ANY_DEPTH, NEGATION_PREFIX, PATH_SEPARATOR};

fn expand_braces(pattern: &str) -> Vec<String> {
    let Some(open) = pattern.find('{') else {
        return vec![pattern.to_string()];
    };
    let Some(close) = pattern[open..].find('}').map(|offset| open + offset) else {
        return vec![pattern.to_string()];
    };
    let (head, tail) = (&pattern[..open], &pattern[close + 1..]);
    pattern[open + 1..close]
        .split(',')
        .flat_map(|choice| expand_braces(&format!("{head}{choice}{tail}")))
        .collect()
}

fn class_matches(class: &[char], candidate: char) -> bool {
    let (negated, members) = match class.first() {
        Some('!') | Some('^') => (true, &class[1..]),
        _ => (false, class),
    };
    let mut found = false;
    let mut index = 0;
    while index < members.len() {
        if index + 2 < members.len() && members[index + 1] == '-' {
            found |= (members[index]..=members[index + 2]).contains(&candidate);
            index += 3;
        } else {
            found |= members[index] == candidate;
            index += 1;
        }
    }
    found != negated
}

fn segment_matches(pattern: &[char], name: &[char]) -> bool {
    let Some(&first) = pattern.first() else {
        return name.is_empty();
    };
    match first {
        '*' => (0..=name.len()).any(|skip| segment_matches(&pattern[1..], &name[skip..])),
        '?' => !name.is_empty() && segment_matches(&pattern[1..], &name[1..]),
        '[' => match pattern.iter().position(|&ch| ch == ']') {
            Some(end) if end > 1 => {
                !name.is_empty()
                    && class_matches(&pattern[1..end], name[0])
                    && segment_matches(&pattern[end + 1..], &name[1..])
            }
            _ => name.first() == Some(&'[') && segment_matches(&pattern[1..], &name[1..]),
        },
        literal => name.first() == Some(&literal) && segment_matches(&pattern[1..], &name[1..]),
    }
}

fn segments_match(pattern: &[&str], path: &[&str]) -> bool {
    let Some(&first) = pattern.first() else {
        return path.is_empty();
    };
    if first == GLOB_ANY_DEPTH {
        let least = usize::from(pattern.len() == 1);
        return (least..=path.len()).any(|skip| segments_match(&pattern[1..], &path[skip..]));
    }
    let Some(&name) = path.first() else {
        return false;
    };
    let pattern_chars: Vec<char> = first.chars().collect();
    let name_chars: Vec<char> = name.chars().collect();
    segment_matches(&pattern_chars, &name_chars) && segments_match(&pattern[1..], &path[1..])
}

/// True when `path` (relative to the repository root, `/` separated) matches `pattern`.
pub fn matches_pattern(pattern: &str, path: &str) -> bool {
    let path_segments: Vec<&str> = path.split(PATH_SEPARATOR).collect();
    expand_braces(pattern).iter().any(|expanded| {
        let pattern_segments: Vec<&str> = expanded.split(PATH_SEPARATOR).collect();
        segments_match(&pattern_segments, &path_segments)
    })
}

/// True when `path` matches a pattern of the list and none of its `!` patterns.
pub fn matches_any(patterns: &[String], path: &str) -> bool {
    let mut included = false;
    for pattern in patterns {
        match pattern.strip_prefix(NEGATION_PREFIX) {
            Some(excluded) if matches_pattern(excluded, path) => return false,
            Some(_) => {}
            None => included |= matches_pattern(pattern, path),
        }
    }
    included
}

#[cfg(test)]
#[path = "../../tests/unit/policy_glob_tests.rs"]
mod tests;
