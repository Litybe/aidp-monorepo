use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;
use serde_json::json;

const CONFIG_NAME: &str = "config.json";
const BACKUP_NAME: &str = "config.json.bak";

#[test]
fn a_missing_file_reads_as_an_empty_document() {
    let workspace = TempWorkspace::new("provider-config-missing");
    let document = load_document(&workspace.child(CONFIG_NAME)).unwrap();
    assert_eq!(document, json!({}));
}

#[test]
fn a_file_that_is_not_json_is_a_conflict_and_is_left_alone() {
    let workspace = TempWorkspace::new("provider-config-broken");
    let file = workspace.child(CONFIG_NAME);
    std::fs::write(&file, "{ \"providers\": [").unwrap();
    let failure = load_document(&file).unwrap_err();
    assert!(matches!(
        failure,
        ProviderSettingsFailure::Api(ApiStatus::Conflict, _)
    ));
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "{ \"providers\": ["
    );
}

#[test]
fn a_top_level_that_is_not_an_object_is_a_conflict() {
    let workspace = TempWorkspace::new("provider-config-array");
    let file = workspace.child(CONFIG_NAME);
    std::fs::write(&file, "[1]").unwrap();
    assert!(matches!(
        load_document(&file),
        Err(ProviderSettingsFailure::Api(ApiStatus::Conflict, _))
    ));
}

#[test]
fn a_rewrite_creates_the_directory_and_keeps_no_backup_of_nothing() {
    let workspace = TempWorkspace::new("provider-config-create");
    let file = workspace.child(".aidp").join(CONFIG_NAME);
    write_document(&file, &json!({ "providers": {} })).unwrap();
    assert_eq!(load_document(&file).unwrap(), json!({ "providers": {} }));
    assert!(!backup_path(&file).exists());
}

#[test]
fn a_rewrite_keeps_the_other_keys_and_one_backup_of_the_previous_copy() {
    let workspace = TempWorkspace::new("provider-config-rewrite");
    let file = workspace.child(CONFIG_NAME);
    let first = json!({ "vault": "D:/vault", "providers": { "default": "claude" } });
    let second = json!({ "vault": "D:/vault", "providers": { "default": "auto" } });
    let third = json!({ "vault": "D:/vault", "providers": {} });
    write_document(&file, &first).unwrap();
    write_document(&file, &second).unwrap();
    write_document(&file, &third).unwrap();
    assert_eq!(load_document(&file).unwrap(), third);
    let backup: Value =
        serde_json::from_str(&std::fs::read_to_string(workspace.child(BACKUP_NAME)).unwrap())
            .unwrap();
    assert_eq!(backup, second);
}

#[test]
fn a_leftover_named_like_the_old_temporary_file_does_not_block_a_rewrite() {
    let workspace = TempWorkspace::new("provider-config-leftover");
    let file = workspace.child(CONFIG_NAME);
    std::fs::create_dir_all(workspace.child("config.json.tmp")).unwrap();
    write_document(&file, &json!({ "a": 1 })).unwrap();
    assert_eq!(load_document(&file).unwrap(), json!({ "a": 1 }));
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::os::unix::fs::{symlink, PermissionsExt};

    fn mode(path: &std::path::Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn a_new_file_is_owner_only_and_an_existing_one_keeps_its_mode_with_its_backup() {
        let workspace = TempWorkspace::new("provider-config-mode");
        let file = workspace.child(CONFIG_NAME);
        write_document(&file, &json!({ "a": 1 })).unwrap();
        assert_eq!(mode(&file), 0o600);
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o640)).unwrap();
        write_document(&file, &json!({ "a": 2 })).unwrap();
        assert_eq!(mode(&file), 0o640);
        assert_eq!(mode(&backup_path(&file)), 0o640);
        assert!(std::fs::read_dir(file.parent().unwrap())
            .unwrap()
            .all(|entry| !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".tmp")));
    }

    #[test]
    fn a_symlinked_config_is_followed_and_the_link_stays() {
        let workspace = TempWorkspace::new("provider-config-link");
        let real = workspace.child("real.json");
        let link = workspace.child(CONFIG_NAME);
        std::fs::write(&real, "{}").unwrap();
        symlink(&real, &link).unwrap();
        write_document(&link, &json!({ "a": 1 })).unwrap();
        assert!(std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(load_document(&real).unwrap(), json!({ "a": 1 }));
        assert!(workspace.child("real.json.bak").exists());
    }
}
