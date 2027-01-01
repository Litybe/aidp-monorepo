//! Jaccard similarity of two sets, from their sizes.

/// Shared members over all members; zero when both sets are empty.
pub fn jaccard(shared: usize, left: usize, right: usize) -> f64 {
    let union = left + right - shared;
    if union == 0 {
        0.0
    } else {
        shared as f64 / union as f64
    }
}

#[cfg(test)]
#[path = "../tests/unit/jaccard_tests.rs"]
mod tests;
