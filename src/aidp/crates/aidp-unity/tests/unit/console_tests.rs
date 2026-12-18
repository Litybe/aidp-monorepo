use super::*;
use aidp_testkit::TempWorkspace;
use serde_json::json;
use std::fs;

#[test]
fn parses_compiler_errors_warnings_and_stack_traces() {
    let log = "Assets/Scripts/Player.cs(42,13): error CS1002: ; expected\n\
Assets/Scripts/Enemy.cs(10,5): warning CS0168: The variable 'x' is declared but never used\n\
NullReferenceException: Object reference not set to an instance of an object\n\
  at Player.Update () [0x00001] in Assets/Scripts/Player.cs:45\n\
  at UnityEngine.MonoBehaviour:Update ()\n\
Normal info line\n";
    let entries = parse_editor_log(log);
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].level, UnityConsoleLevel::Error);
    assert_eq!(entries[0].file.as_deref(), Some("Assets/Scripts/Player.cs"));
    assert_eq!(entries[0].line, Some(42));
    assert_eq!(entries[1].level, UnityConsoleLevel::Warning);
    assert_eq!(entries[2].level, UnityConsoleLevel::Error);
    assert!(entries[2]
        .stack
        .as_deref()
        .unwrap()
        .contains("Player.Update"));
}

#[test]
fn plain_debug_log_lines_are_log_level() {
    assert_eq!(
        classify_log_line("Debug:Log (UnityEngine.Object)"),
        Some(UnityConsoleLevel::Log)
    );
    assert_eq!(classify_log_line("Normal info line"), None);
}

#[test]
fn collects_from_compile_heartbeat_and_editor_log_with_level_filter() {
    let ws = TempWorkspace::new("gw-unity-console");
    let compile_dir = ws.path().join(".aidp").join("compile").join("results");
    fs::create_dir_all(&compile_dir).unwrap();
    fs::write(
        compile_dir.join("c1.json"),
        json!({ "id": "c1", "ok": false, "errors": [{ "file": "Assets/A.cs", "line": 7, "message": "CS0103: missing" }] }).to_string(),
    )
    .unwrap();
    let log_file = ws.path().join("Editor.log");
    fs::write(&log_file, "Assets/B.cs(3,1): warning CS0219: unused\n").unwrap();

    let all = collect_console("p1", ws.path(), Some(&log_file), None, 50);
    assert_eq!(all.entries.len(), 2);
    assert_eq!(all.entries[0].source, SOURCE_COMPILE);
    assert_eq!(all.entries[1].level, UnityConsoleLevel::Warning);

    let only_warnings = collect_console("p1", ws.path(), Some(&log_file), Some(LEVEL_WARNING), 50);
    assert_eq!(only_warnings.entries.len(), 1);
    assert_eq!(only_warnings.entries[0].level, UnityConsoleLevel::Warning);
}

#[test]
fn same_error_from_compile_and_editor_log_is_listed_once() {
    let ws = TempWorkspace::new("gw-unity-console-dedupe");
    let compile_dir = ws.path().join(".aidp").join("compile").join("results");
    fs::create_dir_all(&compile_dir).unwrap();
    fs::write(
        compile_dir.join("c1.json"),
        json!({ "id": "c1", "ok": false, "errors": [{ "file": "Assets/A.cs", "line": 7, "message": "CS0103: missing" }] }).to_string(),
    )
    .unwrap();
    let log_file = ws.path().join("Editor.log");
    fs::write(&log_file, "Assets/A.cs(7,1): error CS0103: missing\n").unwrap();
    let all = collect_console("p1", ws.path(), Some(&log_file), None, 50);
    assert_eq!(all.entries.len(), 1);
}
