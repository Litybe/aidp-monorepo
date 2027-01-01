use super::*;
use serde_json::json;

fn json_at(home: &Path, file: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(home.join(file)).unwrap()).unwrap()
}

#[test]
fn setup_creates_both_files() {
    let home = tempfile::tempdir().unwrap();
    assert!(!is_ready(home.path()));
    let report = setup(home.path()).unwrap();
    assert_eq!(report.changed.len(), 2);
    assert!(report.restart_required);
    let settings = json_at(home.path(), HOME_SETTINGS_FILE);
    assert_eq!(settings["voice"], json!({ "enabled": true, "mode": "tap" }));
    assert_eq!(settings["language"], "fr");
    let keys = json_at(home.path(), KEYBINDINGS_FILE);
    assert_eq!(keys["bindings"][0]["context"], "Chat");
    assert_eq!(keys["bindings"][0]["bindings"]["f5"], "voice:pushToTalk");
    assert!(is_ready(home.path()));
}

#[test]
fn setup_keeps_other_keys_backs_up_and_is_idempotent() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join(".claude");
    std::fs::create_dir_all(&dir).unwrap();
    let settings = r#"{"model":"opus","language":"en"}"#;
    let keys = r#"{"bindings":[{"context":"Chat","bindings":{"ctrl+e":"chat:externalEditor"}},{"context":"Other","bindings":{"x":"y"}}]}"#;
    std::fs::write(dir.join("settings.json"), settings).unwrap();
    std::fs::write(dir.join("keybindings.json"), keys).unwrap();
    setup(home.path()).unwrap();
    let settings_after = json_at(home.path(), HOME_SETTINGS_FILE);
    assert_eq!(settings_after["model"], "opus");
    assert_eq!(settings_after["language"], "en");
    let keys_after = json_at(home.path(), KEYBINDINGS_FILE);
    assert_eq!(
        keys_after["bindings"][0]["bindings"]["ctrl+e"],
        "chat:externalEditor"
    );
    assert_eq!(
        keys_after["bindings"][0]["bindings"]["f5"],
        "voice:pushToTalk"
    );
    assert_eq!(keys_after["bindings"][1]["bindings"]["x"], "y");
    assert_eq!(
        std::fs::read_to_string(dir.join("settings.json.bak")).unwrap(),
        settings
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("keybindings.json.bak")).unwrap(),
        keys
    );
    let again = setup(home.path()).unwrap();
    assert!(again.changed.is_empty() && !again.restart_required);
}

#[test]
fn setup_refuses_to_overwrite_a_binding() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join(".claude");
    std::fs::create_dir_all(&dir).unwrap();
    let f5 = r#"{"bindings":[{"context":"Chat","bindings":{"f5":"chat:submit"}}]}"#;
    std::fs::write(dir.join("keybindings.json"), f5).unwrap();
    assert!(setup(home.path()).is_err());
    let null = r#"{"bindings":[{"context":"Chat","bindings":{"f5":null}}]}"#;
    std::fs::write(dir.join("keybindings.json"), null).unwrap();
    assert!(setup(home.path()).is_err());
    assert!(!dir.join("settings.json").exists());
}

#[test]
fn an_existing_push_to_talk_binding_is_kept_and_f5_is_added() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join(".claude");
    std::fs::create_dir_all(&dir).unwrap();
    let keys = r#"{"bindings":[{"context":"Chat","bindings":{"space":null,"ctrl+space":"voice:pushToTalk"}}]}"#;
    std::fs::write(dir.join("keybindings.json"), keys).unwrap();
    setup(home.path()).unwrap();
    let after = json_at(home.path(), KEYBINDINGS_FILE);
    let map = &after["bindings"][0]["bindings"];
    assert_eq!(map["ctrl+space"], "voice:pushToTalk");
    assert_eq!(map["space"], Value::Null);
    assert_eq!(map["f5"], "voice:pushToTalk");
}
