//! `GET /api/unity/status` (C3) and its compile gate result (C1).
use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct CompileError {
    pub file: String,
    pub line: u32,
    pub column: Option<u32>,
    pub message: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CompileResult {
    pub id: String,
    pub ok: bool,
    pub errors: Vec<CompileError>,
    pub warnings: u32,
    pub duration_ms: f64,
    pub unity_version: Option<String>,
    pub finished_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LockHolder {
    pub flow_key: String,
    /// `GH-214`.
    pub ticket_key: String,
    pub step_id: String,
    pub since: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UnityEditor {
    pub running: bool,
    pub pid: Option<u64>,
    pub project_path: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UnityLock {
    pub held: bool,
    pub holder: Option<LockHolder>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Playtest {
    pub id: String,
    pub passed: bool,
    pub finished_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UnityStatus {
    pub editor: UnityEditor,
    pub lock: UnityLock,
    pub last_compile: Option<CompileResult>,
    pub last_playtest: Option<Playtest>,
}

/// `GH-214` becomes `#214`; anything else is kept as is.
pub fn ticket_label(ticket_key: &str) -> String {
    match ticket_key.strip_prefix("GH-") {
        Some(n) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => format!("#{n}"),
        _ => ticket_key.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        assert_eq!(ticket_label("GH-214"), "#214");
        assert_eq!(ticket_label("ABC-1"), "ABC-1");
        assert_eq!(ticket_label("GH-x"), "GH-x");
    }

    #[test]
    fn status_parses_with_nulls() {
        let s: UnityStatus = serde_json::from_str(
            r#"{"editor":{"running":true,"pid":12,"projectPath":null},"lock":{"held":true,"holder":null},"lastCompile":null,"lastPlaytest":{"id":"p","passed":true,"finishedAt":"x"}}"#,
        )
        .unwrap();
        assert!(s.editor.running && s.lock.held && s.last_compile.is_none());
        assert_eq!(s.editor.pid, Some(12));
    }
}
