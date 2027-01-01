//! The one kebab-case identity of a folded text.

/// The ASCII alphanumeric words of `folded` joined by `-`, at most `max_chars`, no trailing `-`.
pub fn slug(folded: &str, max_chars: usize) -> String {
    let joined = folded
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let cut: String = joined.chars().take(max_chars).collect();
    cut.trim_end_matches('-').to_string()
}

#[cfg(test)]
#[path = "../tests/unit/slug_tests.rs"]
mod tests;
