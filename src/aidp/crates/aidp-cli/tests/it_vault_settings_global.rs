//! Every command, not only the memory ones, runs on the vault's system settings.

use crate::common::*;
use serde_json::Value;

fn gateway_dir(ws: &aidp_testkit::temp_workspace::TempWorkspace) -> std::path::PathBuf {
    ws.child("home").join(".aidp").join("gateway")
}

fn write_config(ws: &aidp_testkit::temp_workspace::TempWorkspace, config: &str) {
    let dir = gateway_dir(ws);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("config.yaml"), config).unwrap();
}

/// Without the early apply the status names the default model.
#[test]
fn memory_model_status_names_the_vault_embedding_model() {
    let ws = workspace();
    write_config(&ws, "agents:\n  embedding_model: my-model\n");

    let output = aidp(&ws)
        .args(["--format", "json", "memory", "model", "status"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let status: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(status["model"], "my-model");
}

/// The harness itself binds `state.db`; `memory list` adds only the `memory` store folder and never a default `config.yaml`.
#[test]
fn a_read_only_command_writes_no_config() {
    let ws = workspace();
    let gateway = gateway_dir(&ws);
    let mut command = aidp(&ws);

    let output = command.args(["memory", "list"]).output().unwrap();

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let mut names: Vec<String> = std::fs::read_dir(&gateway)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with("state.db"))
        .collect();
    names.sort();
    assert_eq!(names, ["memory"]);
}

/// Without resolving `programs.gh` the check reports the bare name as not found.
#[cfg(unix)]
#[test]
fn doctor_reports_the_configured_gh_path() {
    use std::os::unix::fs::PermissionsExt;
    let ws = workspace();
    let tool = ws.child("my-gh");
    std::fs::write(&tool, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
    write_config(&ws, &format!("programs:\n  gh: {}\n", tool.display()));

    let output = aidp(&ws)
        .args(["doctor", "--format", "json-compact"])
        .output()
        .unwrap();

    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let detail = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| check["name"] == "external_binaries")
        .and_then(|check| check["detail"].as_str())
        .unwrap()
        .to_string();
    assert!(
        detail.contains(&format!("gh -> {}", tool.display())),
        "{detail}"
    );
}
