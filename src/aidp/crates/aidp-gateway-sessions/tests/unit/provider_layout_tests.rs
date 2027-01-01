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
