//! One JSON log file for the whole test process, so events of any thread are captured.

use std::path::PathBuf;
use std::sync::Once;

fn log_path() -> PathBuf {
    std::env::temp_dir().join(format!(
        "aidp-gateway-test-log-{}.jsonl",
        std::process::id()
    ))
}

/// Installs the process-wide JSON subscriber once; a subscriber already set is left in place.
pub fn install_shared_subscriber() {
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| {
        let path = log_path();
        let subscriber = tracing_subscriber::fmt()
            .json()
            .with_writer(move || {
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path)
                    .expect("shared log file")
            })
            .finish();
        let _ = tracing::subscriber::set_global_default(subscriber);
    });
}

/// The JSON log lines written so far by the process.
pub fn shared_log_lines() -> Vec<serde_json::Value> {
    std::fs::read_to_string(log_path())
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/shared_logs_tests.rs"]
mod tests;
