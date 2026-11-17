use aidp_core::vault::home_dir;
use std::path::PathBuf;

/// Where the daemon persists everything; resolved by `aidp_state` so CLI and daemon agree.
pub fn state_dir() -> anyhow::Result<PathBuf> {
    aidp_state::state_dir()
}

/// The warning for a daemon serving `served` while a CLI process resolves `resolved`; `None` when
/// they are the same directory or the CLI resolution is unavailable.
pub fn state_dir_mismatch_warning(
    served: &std::path::Path,
    resolved: Option<&std::path::Path>,
) -> Option<String> {
    let resolved = resolved?;
    if aidp_state::vault_binding::normalize(served)
        == aidp_state::vault_binding::normalize(resolved)
    {
        return None;
    }
    Some(format!(
        "serving the state directory {} but `aidp` commands run from a shell resolve {} ($AIDP_GATEWAY_DIR, else ~/.aidp/gateway): set AIDP_GATEWAY_DIR={} in that shell or they will read another database",
        served.display(),
        resolved.display(),
        served.display()
    ))
}

/// The ai-dev-pipeline skill root: `$AIDP_SKILL_ROOT`, else the newest generation installed.
pub fn skill_root() -> Option<PathBuf> {
    if let Ok(r) = std::env::var("AIDP_SKILL_ROOT") {
        if !r.is_empty() {
            return Some(PathBuf::from(r));
        }
    }
    let home = home_dir()?;
    for gen in ["v7", "v6", "v5", "v4"] {
        let p = home
            .join(".claude")
            .join("skills")
            .join(format!("ai-dev-pipeline-{gen}"));
        if p.exists() {
            return Some(p);
        }
    }
    None
}

/// "v7" for `.../ai-dev-pipeline-v7` — names the `/run-pipeline-<gen>` slash command.
pub fn skill_generation() -> String {
    skill_root()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
        .map(|n| n.trim_start_matches("ai-dev-pipeline-").to_string())
        .filter(|g| !g.is_empty())
        .unwrap_or_else(|| "v7".to_string())
}

/// Resolves the bundled command even when the skill directory is named by its content hash.
pub(crate) fn configured_skill_generation(root: &std::path::Path) -> String {
    use crate::models::constants::skill_paths::*;
    if let Some(commands) = aidp_core::toolset::commands_dir() {
        for generation in GENERATIONS {
            if commands
                .join(format!(
                    "{RUN_COMMAND_PREFIX}{generation}{COMMAND_EXTENSION}"
                ))
                .is_file()
            {
                return generation.to_string();
            }
        }
    }
    root.file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_prefix(SKILL_DIRECTORY_PREFIX))
        .filter(|generation| GENERATIONS.contains(generation))
        .unwrap_or(crate::models::constants::engine::ENGINE_V7_ALIAS)
        .to_string()
}

#[cfg(test)]
#[path = "../tests/unit/paths_tests.rs"]
mod tests;
