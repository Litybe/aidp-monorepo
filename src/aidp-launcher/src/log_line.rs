/// A line of the log panel, lowercased once on arrival so the filter allocates nothing per frame.
pub struct LogLine {
    pub text: String,
    lower: String,
}

impl LogLine {
    pub fn new(text: String) -> Self {
        let lower = text.to_lowercase();
        Self { text, lower }
    }

    /// `needle` is already lowercase; an empty one keeps everything.
    pub fn matches(&self, needle: &str) -> bool {
        self.lower.contains(needle)
    }
}

#[cfg(test)]
#[path = "../tests/unit/log_line_tests.rs"]
mod tests;
