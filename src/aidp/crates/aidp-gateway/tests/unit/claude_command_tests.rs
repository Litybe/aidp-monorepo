use super::*;
use crate::models::constants::host_auth::HOST_AUTH_ENV;
use crate::models::constants::process::{
    ALLOW_API_KEY_ENV, ANTHROPIC_API_KEY_ENV, ANTHROPIC_AUTH_TOKEN_ENV,
};
use aidp_core::process_runner::ScriptedProcessRunner;

const UUID: &str = "0b7c2e6a-1d2f-4c7e-9a2b-3c4d5e6f7a8b";
const METACHARACTERS: &str = "x\" & calc";

#[test]
fn claude_session_ids_are_checked_for_safe_characters_by_the_provider() {
    let provider = ClaudeCodeProvider::new(Arc::new(ScriptedProcessRunner::new()));
    assert!(provider.validate_session_id(UUID).is_ok());
    assert!(matches!(
        provider.validate_session_id(METACHARACTERS),
        Err(AgentError::InvalidSessionId(message)) if message == INVALID_SESSION_ID_MESSAGE
    ));
}

#[test]
fn claude_program_uses_the_override_only_when_not_blank() {
    assert_eq!(claude_program(None), "claude");
    assert_eq!(claude_program(Some("")), "claude");
    assert_eq!(claude_program(Some("  \t ")), "claude");
    assert_eq!(claude_program(Some(" /opt/bin/claude ")), "/opt/bin/claude");
}

#[test]
fn claude_command_uses_aidp_claude_bin_not_cmd() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("claude.cmd");
    std::fs::write(&bin, "@echo off\r\n").unwrap();
    let _g = aidp_testkit::EnvGuard::set("AIDP_CLAUDE_BIN", bin.to_str().unwrap());
    let cmd = claude_command(&["-p".to_string()], dir.path().to_str().unwrap(), &[]).unwrap();
    let prog = cmd.get_program().to_string_lossy().to_string();
    assert!(prog.ends_with("claude.cmd"), "{prog}");
    assert!(prog != "cmd" && prog != "cmd.exe");
    let args: Vec<String> = cmd
        .get_args()
        .map(|a| a.to_string_lossy().to_string())
        .collect();
    assert!(!args.iter().any(|a| a.eq_ignore_ascii_case("/C")));
    assert_eq!(args.first().map(String::as_str), Some("-p"));
}

#[test]
fn claude_command_without_claude_errors_naming_escape_hatch() {
    let empty = tempfile::tempdir().unwrap();
    let p = empty.path().to_str().unwrap();
    let _g = aidp_testkit::EnvGuard::with(&[("AIDP_CLAUDE_BIN", None), ("PATH", Some(p))]);
    let e = claude_command(&[], p, &[]).unwrap_err().to_string();
    assert!(e.contains("AIDP_CLAUDE_BIN"), "{e}");
}

#[test]
fn claude_command_rejects_non_file_aidp_claude_bin() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("nope.cmd");
    let _g = aidp_testkit::EnvGuard::set("AIDP_CLAUDE_BIN", missing.to_str().unwrap());
    let e = claude_command(&[], dir.path().to_str().unwrap(), &[])
        .unwrap_err()
        .to_string();
    assert!(e.contains("AIDP_CLAUDE_BIN"), "{e}");
}

#[test]
fn claude_command_rejects_relative_aidp_claude_bin() {
    // `Cargo.toml` exists relative to the test cwd, so only the absolute check rejects it.
    let _g = aidp_testkit::EnvGuard::set("AIDP_CLAUDE_BIN", "Cargo.toml");
    let e = claude_command(&[], ".", &[]).unwrap_err().to_string();
    assert!(e.contains("AIDP_CLAUDE_BIN"), "{e}");
}

fn command_env(cmd: &Command, name: &str) -> Option<Option<String>> {
    cmd.get_envs()
        .find(|(key, _)| *key == std::ffi::OsStr::new(name))
        .map(|(_, value)| value.map(|v| v.to_string_lossy().to_string()))
}

#[test]
fn claude_command_keeps_provider_credentials_and_drops_host_auth() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("claude.cmd");
    std::fs::write(&bin, "@echo off\r\n").unwrap();
    let _g = aidp_testkit::EnvGuard::with(&[
        ("AIDP_CLAUDE_BIN", Some(bin.to_str().unwrap())),
        (ALLOW_API_KEY_ENV, None),
    ]);
    let provider_env = [(
        ANTHROPIC_AUTH_TOKEN_ENV.to_string(),
        "provider-token".to_string(),
    )];
    let cmd = claude_command(&[], dir.path().to_str().unwrap(), &provider_env).unwrap();
    assert_eq!(
        command_env(&cmd, ANTHROPIC_AUTH_TOKEN_ENV),
        Some(Some("provider-token".to_string()))
    );
    for host_var in HOST_AUTH_ENV {
        assert_eq!(command_env(&cmd, host_var), Some(None), "{host_var}");
    }
}

#[test]
fn claude_command_without_provider_credentials_strips_inherited_keys_only() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("claude.cmd");
    std::fs::write(&bin, "@echo off\r\n").unwrap();
    let _g = aidp_testkit::EnvGuard::with(&[
        ("AIDP_CLAUDE_BIN", Some(bin.to_str().unwrap())),
        (ALLOW_API_KEY_ENV, None),
    ]);
    let cmd = claude_command(&[], dir.path().to_str().unwrap(), &[]).unwrap();
    assert_eq!(command_env(&cmd, ANTHROPIC_AUTH_TOKEN_ENV), Some(None));
    assert_eq!(command_env(&cmd, ANTHROPIC_API_KEY_ENV), Some(None));
    assert_eq!(command_env(&cmd, HOST_AUTH_ENV[0]), None);
}
