use std::path::{Path, PathBuf};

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

pub use aidp_core::skills::skill_root;

/// "v7" for `.../ai-dev-pipeline-v7`, naming `/run-pipeline-<gen>`; a content-hash directory
/// resolves to the installed command.
pub fn configured_skill_generation(root: &std::path::Path) -> String {
    use crate::models::constants::skill_paths::*;
    use aidp_core::models::constants::skills::{
        INSTALLED_SKILL_DIRECTORY_PREFIX, INSTALLED_SKILL_GENERATIONS,
    };
    if let Some(commands) = aidp_core::toolset::commands_dir() {
        for generation in INSTALLED_SKILL_GENERATIONS {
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
        .and_then(|name| name.strip_prefix(INSTALLED_SKILL_DIRECTORY_PREFIX))
        .filter(|generation| INSTALLED_SKILL_GENERATIONS.contains(generation))
        .unwrap_or(crate::models::constants::engine::ENGINE_V7_ALIAS)
        .to_string()
}

/// [`aidp_util::paths::path_key`] of the canonical form, when the path exists.
pub fn normalize_path(path: &Path) -> String {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    aidp_util::paths::path_key(&resolved.to_string_lossy())
}

#[cfg(test)]
#[path = "../tests/unit/paths_tests.rs"]
mod tests;
