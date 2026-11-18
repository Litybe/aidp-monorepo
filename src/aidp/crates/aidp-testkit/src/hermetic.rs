//! Child processes of a test never inherit an `AIDP_*` variable of the developer's machine.

use aidp_state::models::constants::paths::GATEWAY_DIR_ENV;
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

/// Prefix of every variable aidp reads.
const AIDP_PREFIX: &str = "AIDP_";
/// Variable naming the vault of a child.
const VAULT_ENV: &str = "AIDP_VAULT";

/// Names of the `AIDP_*` variables of this process, those a child would inherit.
pub fn inherited_aidp_variables() -> Vec<OsString> {
    std::env::vars_os()
        .map(|(name, _)| name)
        .filter(|name| name.to_string_lossy().starts_with(AIDP_PREFIX))
        .collect()
}

/// Removes every inherited `AIDP_*` variable from `command`; set the ones the test needs after.
pub fn scrub_aidp_environment(command: &mut Command) -> &mut Command {
    for name in inherited_aidp_variables() {
        command.env_remove(name);
    }
    command
}

/// [`scrub_aidp_environment`], then pins the state directory and the vault of the child.
pub fn pin_state<'a>(command: &'a mut Command, state_dir: &Path, vault: &Path) -> &'a mut Command {
    scrub_aidp_environment(command)
        .env(GATEWAY_DIR_ENV, state_dir)
        .env(VAULT_ENV, vault)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EnvGuard;

    const PROBE: &str = "AIDP_TESTKIT_HERMETIC_PROBE";

    #[test]
    fn an_inherited_aidp_variable_is_removed_and_a_pinned_one_wins() {
        let _guard = EnvGuard::with(&[(PROBE, Some("leak")), ("AIDP_GATEWAY_DIR", Some("/real"))]);
        let mut command = Command::new("true");
        pin_state(
            &mut command,
            Path::new("/pinned/state"),
            Path::new("/pinned/vault"),
        );
        let envs: Vec<(String, Option<String>)> = command
            .get_envs()
            .map(|(name, value)| {
                (
                    name.to_string_lossy().into_owned(),
                    value.map(|v| v.to_string_lossy().into_owned()),
                )
            })
            .collect();
        assert!(envs.contains(&(PROBE.to_string(), None)));
        assert!(envs.contains(&(
            "AIDP_GATEWAY_DIR".to_string(),
            Some("/pinned/state".to_string())
        )));
        assert!(envs.contains(&("AIDP_VAULT".to_string(), Some("/pinned/vault".to_string()))));
    }
}
