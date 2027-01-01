//! The final `claude` command: program, arguments and the environment it adds or removes.

use std::collections::BTreeMap;
use std::path::Path;

use aidp_testkit::env_guard::EnvGuard;

use aidp_core::models::process::ProcessSpec;

use super::{claude_command, claude_program, resolved_spec};

const UPDATE_ENV: &str = "UPDATE_GOLDEN";
const FIXTURE: &str = "tests/fixtures/claude_argv/command_env.json";
const CLAUDE_BIN_KEY: &str = "AIDP_CLAUDE_BIN";
const SKILL_ROOT_KEY: &str = "AIDP_SKILL_ROOT";
const ALLOW_API_KEY: &str = "AIDP_ALLOW_API_KEY";
const BIN_PLACEHOLDER: &str = "<claude-bin>";
const SKILL_ROOT: &str = "/skill-root";
const WORK_DIR: &str = ".";
const PROGRAM: &str = "claude";

fn recorded(allow_api_key: Option<&str>) -> serde_json::Value {
    let bin = std::env::current_exe().unwrap();
    let _env = EnvGuard::with(&[
        (CLAUDE_BIN_KEY, Some(bin.to_str().unwrap())),
        (SKILL_ROOT_KEY, Some(SKILL_ROOT)),
        (ALLOW_API_KEY, allow_api_key),
    ]);
    let command = claude_command(
        PROGRAM,
        &["-p".to_string(), "--verbose".to_string()],
        WORK_DIR,
        &[("EXTRA".to_string(), "value".to_string())],
    )
    .unwrap();
    let program = command.get_program().to_string_lossy().to_string();
    let envs: BTreeMap<String, Option<String>> = command
        .get_envs()
        .map(|(key, value)| {
            (
                key.to_string_lossy().to_string(),
                value.map(|value| value.to_string_lossy().to_string()),
            )
        })
        .collect();
    serde_json::json!({
        "program": if program == bin.to_string_lossy() { BIN_PLACEHOLDER.to_string() } else { program },
        "args": command.get_args().map(|arg| arg.to_string_lossy().to_string()).collect::<Vec<_>>(),
        "cwd": command.get_current_dir().map(|dir| dir.to_string_lossy().to_string()),
        "envs": envs,
    })
}

/// The environment delta of the child: added variables, and the removed credential variables.
#[test]
fn it_claude_command_environment_delta_is_stable() {
    let cases = serde_json::json!({
        "api_key_stripped": recorded(None),
        "api_key_allowed": recorded(Some("1")),
    });
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
    if std::env::var(UPDATE_ENV).is_ok() {
        std::fs::write(&path, serde_json::to_string_pretty(&cases).unwrap() + "\n").unwrap();
    }
    let expected: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(expected, cases);
}

#[test]
fn claude_command_uses_aidp_claude_bin_not_cmd() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("claude.cmd");
    std::fs::write(&bin, "@echo off\r\n").unwrap();
    let _g = aidp_testkit::env_guard::EnvGuard::set("AIDP_CLAUDE_BIN", bin.to_str().unwrap());
    let cmd = claude_command(
        PROGRAM,
        &["-p".to_string()],
        dir.path().to_str().unwrap(),
        &[],
    )
    .unwrap();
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
    let _g =
        aidp_testkit::env_guard::EnvGuard::with(&[("AIDP_CLAUDE_BIN", None), ("PATH", Some(p))]);
    let e = claude_command(PROGRAM, &[], p, &[])
        .unwrap_err()
        .to_string();
    assert!(e.contains("AIDP_CLAUDE_BIN"), "{e}");
}

#[test]
fn claude_command_rejects_non_file_aidp_claude_bin() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("nope.cmd");
    let _g = aidp_testkit::env_guard::EnvGuard::set("AIDP_CLAUDE_BIN", missing.to_str().unwrap());
    let e = claude_command(PROGRAM, &[], dir.path().to_str().unwrap(), &[])
        .unwrap_err()
        .to_string();
    assert!(e.contains("AIDP_CLAUDE_BIN"), "{e}");
}

#[test]
fn claude_command_rejects_relative_aidp_claude_bin() {
    // `Cargo.toml` exists relative to the test cwd, so only the absolute check rejects it.
    let _g = aidp_testkit::env_guard::EnvGuard::set("AIDP_CLAUDE_BIN", "Cargo.toml");
    let e = claude_command(PROGRAM, &[], ".", &[])
        .unwrap_err()
        .to_string();
    assert!(e.contains("AIDP_CLAUDE_BIN"), "{e}");
}

/// `AIDP_CLAUDE_BIN` wins over the configured program, whatever that program is.
#[test]
fn claude_program_prefers_aidp_claude_bin_over_the_configured_program() {
    let bin = std::env::current_exe().unwrap();
    let _g = aidp_testkit::env_guard::EnvGuard::set("AIDP_CLAUDE_BIN", bin.to_str().unwrap());
    assert_eq!(claude_program("./bin/claude").unwrap(), bin);
}

/// A configured program with a separator is taken from the daemon's directory, as given.
#[test]
fn claude_program_anchors_a_relative_program_in_the_working_directory() {
    let _g = aidp_testkit::env_guard::EnvGuard::with(&[("AIDP_CLAUDE_BIN", None)]);
    assert_eq!(
        claude_program("./bin/claude").unwrap(),
        std::env::current_dir().unwrap().join("./bin/claude")
    );
}

/// An absolute configured program is kept; a bare name is looked up on `PATH`.
#[test]
fn claude_program_keeps_an_absolute_program_and_looks_a_name_up_on_path() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join(if cfg!(windows) {
        "claude.cmd"
    } else {
        "claude"
    });
    std::fs::write(&bin, "").unwrap();
    let _g = aidp_testkit::env_guard::EnvGuard::with(&[
        ("AIDP_CLAUDE_BIN", None),
        ("PATHEXT", Some(".cmd")),
        ("PATH", Some(dir.path().to_str().unwrap())),
    ]);
    assert_eq!(claude_program(bin.to_str().unwrap()).unwrap(), bin);
    assert_eq!(claude_program("claude").unwrap(), bin);
}

/// `claude_command_removing` applies the extra environment first and removes exactly the named variables.
#[test]
fn claude_command_removing_keeps_what_it_is_not_told_to_remove() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("claude.cmd");
    std::fs::write(&bin, "@echo off\r\n").unwrap();
    let _g = EnvGuard::with(&[(CLAUDE_BIN_KEY, Some(bin.to_str().unwrap()))]);
    let command = super::claude_command_removing(
        PROGRAM,
        &[],
        dir.path().to_str().unwrap(),
        &[("ANTHROPIC_AUTH_TOKEN".to_string(), "own".to_string())],
        &["CLAUDE_CODE_OAUTH_TOKEN".to_string()],
    )
    .unwrap();
    let envs: BTreeMap<String, Option<String>> = command
        .get_envs()
        .map(|(key, value)| {
            (
                key.to_string_lossy().to_string(),
                value.map(|value| value.to_string_lossy().to_string()),
            )
        })
        .collect();
    assert_eq!(envs["ANTHROPIC_AUTH_TOKEN"].as_deref(), Some("own"));
    assert_eq!(envs["CLAUDE_CODE_OAUTH_TOKEN"], None);
    assert!(!envs.contains_key("ANTHROPIC_API_KEY"));
}

/// The spec handed to the system runner: resolved program, cwd untouched, own process group.
#[test]
fn resolved_spec_owns_its_group_and_keeps_the_cwd_and_stdio() {
    let bin = std::env::current_exe().unwrap();
    let _env = EnvGuard::with(&[
        (CLAUDE_BIN_KEY, Some(bin.to_str().unwrap())),
        (SKILL_ROOT_KEY, Some(SKILL_ROOT)),
    ]);
    let mut spec = ProcessSpec::new(PROGRAM).cwd(WORK_DIR);
    spec.piped_stderr = true;
    let resolved = resolved_spec(&spec).unwrap();
    assert_eq!(resolved.program, bin.to_str().unwrap());
    assert_eq!(resolved.cwd.as_deref(), Some(Path::new(WORK_DIR)));
    assert_eq!(resolved.envs[SKILL_ROOT_KEY], SKILL_ROOT);
    assert!(resolved.owned_process_group && resolved.piped_stderr);
    assert!(!resolved.piped_stdin);
}
