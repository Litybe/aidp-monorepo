//! A missing vault directory is announced, and a `config.yaml` that does not parse is never
//! replaced by defaults nor rewritten.

use crate::common::*;
use std::fs;

const BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];
const BROKEN_YAML: &str = "dispatcher:\n  paused: [unclosed\n";
const AUTOMATIONS_FILE: &str = "automations.json";
const CORRUPT_AUTOMATIONS: &str = "[{ \"id\": \"broken";
const GATEWAY_DOCUMENTS_CHECK: &str = "gateway_documents";
const PAUSED_YAML: &str = "dispatcher:\n  paused: true\n";

fn config_path(ws: &aidp_testkit::temp_workspace::TempWorkspace) -> std::path::PathBuf {
    fs::create_dir_all(ws.child("vault")).unwrap();
    let store = ticket_store(ws);
    drop(store);
    aidp_tickets::state_access::config_file(&ws.child("vault")).unwrap()
}

#[test]
fn a_missing_vault_directory_is_a_warning_for_reads_and_an_error_for_file_commands() {
    let ws = workspace();
    let missing = ws.child("no-such-vault");
    let list = aidp(&ws)
        .args(["ticket", "--vault"])
        .arg(&missing)
        .arg("list")
        .output()
        .unwrap();
    assert_eq!(list.status.code(), Some(0), "{:?}", list);
    let stderr = String::from_utf8_lossy(&list.stderr);
    assert!(
        stderr.contains("vault directory does not exist"),
        "{stderr}"
    );
    assert!(!missing.exists());

    let import = aidp(&ws)
        .args(["ticket", "--vault"])
        .arg(&missing)
        .arg("import")
        .output()
        .unwrap();
    assert_eq!(import.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&import.stderr).contains("does not exist"));

    fs::create_dir_all(&missing).unwrap();
    let again = aidp(&ws)
        .args(["ticket", "--vault"])
        .arg(&missing)
        .arg("list")
        .output()
        .unwrap();
    assert!(!String::from_utf8_lossy(&again.stderr).contains("does not exist"));
}

#[test]
fn a_config_file_with_a_utf8_bom_is_read() {
    let ws = workspace();
    let file = config_path(&ws);
    let mut bytes = BOM.to_vec();
    bytes.extend_from_slice(PAUSED_YAML.as_bytes());
    fs::write(&file, &bytes).unwrap();
    let output = aidp(&ws)
        .args(["ticket", "--vault"])
        .arg(ws.child("vault"))
        .arg("list")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{:?}", output);
    assert_eq!(fs::read(&file).unwrap(), bytes);
}

#[test]
fn an_invalid_config_file_fails_the_command_and_stays_byte_identical() {
    let ws = workspace();
    let file = config_path(&ws);
    fs::write(&file, BROKEN_YAML).unwrap();
    let output = aidp(&ws)
        .args(["ticket", "--vault"])
        .arg(ws.child("vault"))
        .arg("list")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{:?}", output);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("invalid") && stderr.contains("config.yaml"),
        "{stderr}"
    );
    assert_eq!(fs::read(&file).unwrap(), BROKEN_YAML.as_bytes());
}

#[test]
fn doctor_reports_a_gateway_document_that_cannot_be_read() {
    let ws = workspace();
    let dir = gateway_dir(&ws);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join(AUTOMATIONS_FILE);
    fs::write(&file, CORRUPT_AUTOMATIONS).unwrap();
    let output = aidp(&ws)
        .args(["doctor", "--format", "json-compact"])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let check = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| check["name"] == GATEWAY_DOCUMENTS_CHECK)
        .unwrap_or_else(|| panic!("{report}"));
    assert_eq!(check["ok"], false);
    assert!(check["detail"].as_str().unwrap().contains(AUTOMATIONS_FILE));
    assert_eq!(fs::read(&file).unwrap(), CORRUPT_AUTOMATIONS.as_bytes());
}
