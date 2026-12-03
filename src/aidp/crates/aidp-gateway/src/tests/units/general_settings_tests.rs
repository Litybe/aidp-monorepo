use super::*;
use crate::workspace_resolver::allowed_roots;
use aidp_testkit::TempWorkspace;

fn no_env(_: &str) -> Option<String> {
    None
}

fn abs(name: &str) -> String {
    std::env::temp_dir()
        .join(name)
        .to_string_lossy()
        .into_owned()
}

#[test]
fn get_reports_values_effective_env_defaults_and_restart() {
    let doc = json!({ "vault": abs("v"), "daemon": { "max_chain_depth": 5 }, "other": 1 });
    let env = |name: &str| (name == ENV_MAX_CHAIN_DEPTH).then(|| "8".to_string());
    let reply = view(&doc, &env);
    assert_eq!(reply["values"]["daemon"]["max_chain_depth"], 5);
    assert_eq!(reply["values"]["daemon"]["allowed_roots"], Value::Null);
    assert_eq!(reply["effective"]["daemon"]["max_chain_depth"], 8);
    assert_eq!(reply["effective"]["sessions"]["max_parallel"], 3);
    assert_eq!(reply["env"][KEY_MAX_CHAIN_DEPTH], ENV_MAX_CHAIN_DEPTH);
    assert_eq!(reply["env"].as_object().unwrap().len(), 1);
    assert_eq!(
        reply["defaults"]["daemon"]["automation_max_utilization"],
        0.9
    );
    assert_eq!(reply["defaults"]["sessions"]["auto_close"], Value::Null);
    assert_eq!(reply["restart"], json!(["vault", "daemon.allowed_origins"]));
}

#[test]
fn put_merges_removes_on_null_keeps_other_keys_and_the_backup() {
    let workspace = TempWorkspace::new("general-settings-put");
    let file = workspace.child("config.json");
    std::fs::write(
        &file,
        json!({ "providers": [], "daemon": { "max_chain_depth": 4, "allowed_origins": ["http://a"] } })
            .to_string(),
    )
    .unwrap();
    let body = json!({ "daemon": { "max_chain_depth": null, "automation_max_utilization": 0.5 },
                       "sessions": { "auto_close": false }, "clone_root": abs("c") });
    let (status, reply) = replace(&file, &body, &no_env).unwrap();
    assert_eq!(status, 200);
    assert_eq!(reply["reloadRequired"], false);
    let stored: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(stored["providers"], json!([]));
    assert_eq!(stored["daemon"]["allowed_origins"], json!(["http://a"]));
    assert_eq!(stored["daemon"]["automation_max_utilization"], 0.5);
    assert!(stored["daemon"].get("max_chain_depth").is_none());
    assert_eq!(stored["sessions"]["auto_close"], false);
    assert!(workspace.child("config.json.bak").exists());
    let (_, reply) = replace(
        &file,
        &json!({ "daemon": { "allowed_origins": ["https://b"] } }),
        &no_env,
    )
    .unwrap();
    assert_eq!(reply["reloadRequired"], true);
}

#[test]
fn put_refuses_bad_values_with_issues_and_writes_nothing() {
    let workspace = TempWorkspace::new("general-settings-bad");
    let file = workspace.child("config.json");
    let body = json!({ "vault": "relative", "daemon": { "max_chain_depth": 99,
        "allowed_origins": ["ftp://x"], "nope": 1 }, "sessions": { "default_permission_mode": "yolo" } });
    let (status, reply) = replace(&file, &body, &no_env).unwrap();
    assert_eq!(status, 400);
    let keys: Vec<&str> = reply["issues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["key"].as_str().unwrap())
        .collect();
    for key in [
        KEY_VAULT,
        KEY_MAX_CHAIN_DEPTH,
        KEY_ALLOWED_ORIGINS,
        "daemon.nope",
        KEY_PERMISSION_MODE,
    ] {
        assert!(keys.contains(&key), "{key} in {keys:?}");
    }
    assert!(!file.exists());
}

#[test]
fn call_sites_read_the_config_and_the_env_wins() {
    let doc = json!({ "daemon": { "allowed_roots": [abs("r1"), abs("r2")], "max_chain_depth": 6,
        "automation_max_utilization": 0.4, "allowed_origins": ["http://o"] },
        "sessions": { "auto_close": true, "max_parallel": 5 } });
    assert_eq!(max_chain_depth(&doc), Some(6));
    assert_eq!(automation_max_utilization(&doc), Some(0.4));
    assert_eq!(auto_close(&doc), Some(true));
    assert_eq!(max_parallel(&doc), Some(5));
    assert_eq!(allowed_origins(&doc), vec!["http://o".to_string()]);
    assert_eq!(max_chain_depth(&json!({})), None);
    assert_eq!(
        max_chain_depth(&json!({ "daemon": { "max_chain_depth": 50 } })),
        None
    );
    let roots = allowed_roots(allowed_roots_joined(&doc), &[], None);
    assert_eq!(roots.len(), 2);
    let env = std::ffi::OsString::from(abs("env"));
    let roots = allowed_roots(Some(env.clone()), &[], None);
    assert_eq!(roots.len(), 1);
    let project = std::path::PathBuf::from(abs("project"));
    let roots = allowed_roots(Some(env), std::slice::from_ref(&project), None);
    assert_eq!(roots.len(), 2);
    assert!(roots.contains(&project));
}
