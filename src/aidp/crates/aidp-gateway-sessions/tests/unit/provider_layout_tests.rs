use super::*;
use std::path::Path;

#[test]
fn the_antigravity_and_hermes_files_sit_under_the_user_folders() {
    let home = Path::new("home");
    let local = Path::new("local");
    let resolve =
        |path: aidp_agents::models::layout_path::LayoutPath| path.resolve(Some(home), Some(local));
    let antigravity = layout_of(ProviderRunner::Antigravity);
    assert_eq!(
        antigravity.mcp_config.and_then(resolve),
        Some(home.join(".gemini").join("config").join("mcp_config.json"))
    );
    assert_eq!(
        antigravity.agents_file.and_then(resolve),
        Some(home.join(".gemini").join("AGENTS.md"))
    );
    let hermes = layout_of(ProviderRunner::Hermes);
    assert_eq!(
        hermes.mcp_config.and_then(resolve),
        Some(local.join("hermes").join("config.yaml"))
    );
    assert_eq!(
        hermes
            .skill_roots
            .into_iter()
            .filter_map(resolve)
            .collect::<Vec<_>>(),
        [
            home.join(".hermes").join("skills"),
            local.join("hermes").join("skills")
        ]
    );
}

#[test]
fn the_default_provider_reports_a_config_it_cannot_load() {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(home.path().join(".aidp")).unwrap();
    std::fs::write(home.path().join(".aidp").join("config.json"), "{").unwrap();
    let path = home.path().to_string_lossy();
    let _env = aidp_testkit::env_guard::EnvGuard::with(&[
        ("HOME", Some(path.as_ref())),
        ("USERPROFILE", Some(path.as_ref())),
    ]);

    let logs = crate::captured_logs::logs_of(|| assert!(default_provider().is_some()));

    assert!(logs.contains("config.json"), "{logs}");
}
