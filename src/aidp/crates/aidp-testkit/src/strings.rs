//! Owned strings from literals.

/// `values` as owned strings, in order.
pub fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

#[cfg(test)]
#[path = "../tests/unit/strings_tests.rs"]
mod tests;
