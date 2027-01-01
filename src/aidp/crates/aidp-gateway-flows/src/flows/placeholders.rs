//! The `{name}` placeholders of action arguments.

/// The text before the first placeholder of `text`, its name and the text after it.
pub(super) fn next(text: &str) -> Option<(&str, &str, &str)> {
    let (before, rest) = text.split_once('{')?;
    let (name, after) = rest.split_once('}')?;
    Some((before, name, after))
}

/// The placeholder names of `text`, in order.
pub(super) fn names(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some((_, name, after)) = next(rest) {
        found.push(name.to_string());
        rest = after;
    }
    found
}

/// `name` written as a placeholder.
pub(super) fn wrap(name: &str) -> String {
    format!("{{{name}}}")
}

#[cfg(test)]
#[path = "../../tests/unit/placeholders_tests.rs"]
mod tests;
