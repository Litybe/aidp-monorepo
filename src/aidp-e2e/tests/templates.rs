//! Every template of the real skill is valid for the installed binary, initialises and compiles
//! to a workflow script that parses.

use aidp_e2e::{describe, inputs_for, templates, Sandbox};
use serde_json::Value;
use std::path::Path;
use std::process::Command;

const MIN_TEMPLATES: usize = 15;
const REQUIRED_TEMPLATES: &[&str] = &["unity-implement-goal", "art-produce-goal", "map-produce-goal", "flow-doctor"];
const MAX_WORKERS: usize = 4;
const SCRIPT_MARKER: &str = "export const meta";
const NODE: &str = "node";
const NODE_VERSION: &str = "--version";
const NODE_CHECK: &str = "--check";
const SCRIPT_FILE: &str = "workflow.js";
const CHECK_FILE: &str = "workflow.check.js";

#[test]
fn the_skill_ships_the_expected_templates() {
    let ids: Vec<String> = templates().into_iter().map(|(id, _)| id).collect();
    assert!(ids.len() >= MIN_TEMPLATES, "only {} templates", ids.len());
    for id in REQUIRED_TEMPLATES {
        assert!(ids.iter().any(|found| found == id), "missing template {id}");
    }
}

#[test]
fn validate_all_accepts_every_template() {
    let sandbox = Sandbox::new();
    let skill = aidp_e2e::skill_root();
    let output = sandbox
        .aidp()
        .args(["validate", "--all", "--workspace-root"])
        .arg(&skill)
        .output()
        .expect("run aidp validate --all");
    assert!(output.status.success(), "{}", describe(&output));
    let report: Value = serde_json::from_slice(&output.stdout).expect("validate --all prints JSON");
    assert_eq!(report["failed"], 0, "{}", describe(&output));
    assert_eq!(report["total"].as_u64().unwrap() as usize, templates().len());
}

fn node_available() -> bool {
    Command::new(NODE)
        .arg(NODE_VERSION)
        .output()
        .is_ok_and(|output| output.status.success())
}

/// `run init` then `workflow emit` of template `id`, then `node --check` of the wrapped script.
fn compile(id: &str, path: &Path, with_node: bool) -> Result<(), String> {
    let sandbox = Sandbox::new();
    let inputs = serde_json::to_string(&inputs_for(id, path)).unwrap();
    let init = sandbox
        .aidp()
        .args(["run", "init", "--pipeline", id, "--no-vault", "--workspace-root", ".", "--inputs"])
        .arg(&inputs)
        .output()
        .map_err(|error| format!("{id}: run init: {error}"))?;
    if !init.status.success() {
        return Err(format!("{id}: run init\n{}", describe(&init)));
    }
    let run_id = String::from_utf8_lossy(&init.stdout).trim().to_string();
    let script = sandbox.workspace().join(SCRIPT_FILE);
    let emit = sandbox
        .aidp()
        .args(["workflow", "emit", "--run", &run_id, "--workspace-root", ".", "--out"])
        .arg(&script)
        .output()
        .map_err(|error| format!("{id}: workflow emit: {error}"))?;
    if !emit.status.success() {
        return Err(format!("{id}: workflow emit\n{}", describe(&emit)));
    }
    let text = std::fs::read_to_string(&script).map_err(|error| format!("{id}: {error}"))?;
    if !text.contains(SCRIPT_MARKER) {
        return Err(format!("{id}: the emitted script has no `{SCRIPT_MARKER}`"));
    }
    if !with_node {
        return Ok(());
    }
    let wrapped = format!(
        "(async function(args){{\n{}\n}});\n",
        text.replacen(SCRIPT_MARKER, "const meta", 1)
    );
    let check = sandbox.workspace().join(CHECK_FILE);
    std::fs::write(&check, wrapped).unwrap();
    let parsed = Command::new(NODE)
        .arg(NODE_CHECK)
        .arg(&check)
        .output()
        .map_err(|error| format!("{id}: node --check: {error}"))?;
    if parsed.status.success() {
        Ok(())
    } else {
        Err(format!("{id}: node --check\n{}", describe(&parsed)))
    }
}

#[test]
fn every_template_initialises_and_compiles_to_a_parsing_workflow() {
    let all = templates();
    let with_node = node_available();
    if !with_node {
        eprintln!("node not found: the emitted scripts are not parsed");
    }
    let workers = std::thread::available_parallelism()
        .map(|cores| cores.get())
        .unwrap_or(1)
        .clamp(1, MAX_WORKERS);
    let chunk = all.len().div_ceil(workers).max(1);
    let failures: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = all
            .chunks(chunk)
            .map(|templates| {
                scope.spawn(move || {
                    templates
                        .iter()
                        .filter_map(|(id, path)| compile(id, path, with_node).err())
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles.into_iter().flat_map(|handle| handle.join().unwrap()).collect()
    });
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
