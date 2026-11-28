//! The final `claude` command: program, arguments and the environment it adds or removes.

use std::collections::BTreeMap;
use std::path::Path;

use aidp_testkit::EnvGuard;

use crate::sessions::claude_command;

const UPDATE_ENV: &str = "UPDATE_GOLDEN";
const FIXTURE: &str = "tests/fixtures/claude_argv/command_env.json";
const CLAUDE_BIN_KEY: &str = "AIDP_CLAUDE_BIN";
const SKILL_ROOT_KEY: &str = "AIDP_SKILL_ROOT";
const ALLOW_API_KEY: &str = "AIDP_ALLOW_API_KEY";
const BIN_PLACEHOLDER: &str = "<claude-bin>";
const SKILL_ROOT: &str = "/skill-root";
const WORK_DIR: &str = ".";

fn recorded(allow_api_key: Option<&str>) -> serde_json::Value {
    let bin = std::env::current_exe().unwrap();
    let _env = EnvGuard::with(&[
        (CLAUDE_BIN_KEY, Some(bin.to_str().unwrap())),
        (SKILL_ROOT_KEY, Some(SKILL_ROOT)),
        (ALLOW_API_KEY, allow_api_key),
    ]);
    let command = claude_command(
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
