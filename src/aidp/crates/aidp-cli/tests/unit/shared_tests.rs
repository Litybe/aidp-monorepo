use super::*;
use aidp_agents::models::constants::mcp::ANTIGRAVITY_CONFIG_FILE;
use aidp_core::process_runner::{ScriptedOutput, ScriptedProcessRunner, SpawnedChild};
use aidp_util::names::GEMINI_DIR;
use std::io::Read;
use std::process::Output;
use std::sync::{Arc, Mutex};

const SECRET: &str = "s3cr3t-value";
#[cfg(windows)]
const MKLINK_VERB: &str = "mklink";

type Calls = Arc<Mutex<Vec<(Vec<String>, String)>>>;

#[derive(Default)]
struct RecordingRunner {
    calls: Calls,
    fail_when_stdin_contains: Option<String>,
}

struct SharedBuffer(Arc<Mutex<Vec<u8>>>);

impl Write for SharedBuffer {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct RecordedChild {
    args: Vec<String>,
    stdin: Arc<Mutex<Vec<u8>>>,
    calls: Calls,
    fail_when_stdin_contains: Option<String>,
}

impl SpawnedChild for RecordedChild {
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        None
    }

    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        Some(Box::new(SharedBuffer(self.stdin.clone())))
    }

    fn id(&self) -> Option<u32> {
        None
    }

    fn wait(&mut self) -> std::io::Result<i32> {
        let stdin = String::from_utf8(self.stdin.lock().unwrap().clone()).unwrap();
        let failed = self
            .fail_when_stdin_contains
            .as_ref()
            .is_some_and(|marker| stdin.contains(marker));
        self.calls.lock().unwrap().push((self.args.clone(), stdin));
        Ok(i32::from(failed))
    }

    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        self.wait().map(Some)
    }

    fn kill(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl ProcessRunner for RecordingRunner {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<Output> {
        #[cfg(windows)]
        if let [_, verb, _, link, target] = spec.args.as_slice() {
            if verb == MKLINK_VERB {
                junction::create(target, link)?;
                return Ok(Output {
                    status: Default::default(),
                    stdout: Vec::new(),
                    stderr: Vec::new(),
                });
            }
        }
        Err(std::io::Error::other(format!("unused: {}", spec.program)))
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        Ok(Box::new(RecordedChild {
            args: spec.args.clone(),
            stdin: Arc::default(),
            calls: self.calls.clone(),
            fail_when_stdin_contains: self.fail_when_stdin_contains.clone(),
        }))
    }
}

fn servers() -> Map<String, Value> {
    let root: Value = serde_json::from_str(&format!(
        r#"{{"stdio":{{"command":"npx","args":["-y","x"],"env":{{"KEY":"{SECRET}"}}}},
            "web":{{"type":"http","url":"https://h/mcp","headers":{{"Authorization":"{SECRET}"}}}},
            "old":{{"type":"sse","url":"https://h/sse"}}}}"#
    ))
    .unwrap();
    root.as_object().unwrap().clone()
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn skill(home: &Path, base: &str, name: &str) {
    write(
        &home.join(base).join(SKILLS_DIR).join(name).join("SKILL.md"),
        name,
    );
}

fn agents_skill(home: &Path, name: &str) -> PathBuf {
    agents_skills(home).join(name)
}

fn mcp_json(home: &Path) {
    let root = serde_json::json!({ SERVERS_KEY: servers() });
    write(&home.join(AGENTS_DIR).join(MCP_FILE), &root.to_string());
}

fn agy_file(home: &Path) -> PathBuf {
    home.join(".gemini")
        .join("config")
        .join(ANTIGRAVITY_CONFIG_FILE)
}

fn claude_json(home: &Path, current: &Map<String, Value>) {
    write(
        &home.join(CLAUDE_JSON),
        &serde_json::json!({ SERVERS_KEY: current }).to_string(),
    );
}

/// Stdio keeps its fields, http becomes serverUrl, sse is skipped with a warning.
#[test]
fn translation_covers_stdio_http_and_sse() {
    let (out, warnings) = translate_antigravity(&servers());
    assert_eq!(out["stdio"]["command"], "npx");
    assert_eq!(out["stdio"]["env"]["KEY"], SECRET);
    assert_eq!(out["web"]["serverUrl"], "https://h/mcp");
    assert!(out["web"].get("url").is_none() && out["web"].get("type").is_none());
    assert!(!out.contains_key("old"));
    assert_eq!(warnings.len(), 1);
}

/// Plan output and warnings never contain a secret value.
#[test]
fn dry_run_never_prints_secrets() {
    let home = tempfile::tempdir().unwrap();
    mcp_json(home.path());
    let report = sync(home.path(), &RecordingRunner::default(), false).unwrap();
    let text = [report.lines, report.warnings, report.conflicts]
        .concat()
        .join("\n");
    assert!(text.contains("add stdio") && !text.contains(SECRET));
}

/// A real skill is moved, `synced` and `.trash` stay, then a link is made; a second run changes nothing.
#[test]
fn migration_moves_links_and_is_idempotent() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    skill(home, CLAUDE_DIR, "mine");
    skill(home, CLAUDE_DIR, "synced");
    skill(home, CLAUDE_DIR, ".trash");
    skill(home, AGENTS_DIR, "other");
    let runner = RecordingRunner::default();
    sync(home, &runner, true).unwrap();
    assert!(agents_skill(home, "mine").join("SKILL.md").exists());
    assert!(claude_skills(home).join("synced").join("SKILL.md").exists());
    assert!(claude_skills(home).join(".trash").join("SKILL.md").exists());
    assert!(!agents_skill(home, "synced").exists());
    for name in ["mine", "other"] {
        assert!(claude_skills(home).join(name).join("SKILL.md").exists());
        assert!(std::fs::read_link(claude_skills(home).join(name)).is_ok());
    }
    let second = sync(home, &runner, true).unwrap();
    assert!(second.lines.iter().all(|l| !l.starts_with("skills:")));
    assert!(second.conflicts.is_empty());
    assert!(second.warnings.iter().all(|w| !w.starts_with("skills:")));
}

/// A name present on both sides aborts before any change.
#[test]
fn conflict_aborts_without_change() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    skill(home, CLAUDE_DIR, "dup");
    skill(home, CLAUDE_DIR, "fresh");
    skill(home, AGENTS_DIR, "dup");
    mcp_json(home);
    let report = sync(home, &RecordingRunner::default(), true).unwrap();
    assert_eq!(report.conflicts.len(), 1);
    assert!(claude_skills(home).join("fresh").join("SKILL.md").exists());
    assert!(!agents_skill(home, "fresh").exists());
    assert!(!home.join(".gemini").exists());
}

/// A junction in the Claude skills dir is renamed, never followed: its target stays intact.
#[cfg(windows)]
#[test]
fn windows_existing_junction_is_moved_not_followed() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let external = home.join("external").join("ldtk-delete");
    write(&external.join("SKILL.md"), "x");
    std::fs::create_dir_all(claude_skills(home)).unwrap();
    make_link(
        &claude_skills(home).join("ldtk-delete"),
        &external,
        &RecordingRunner::default(),
    )
    .unwrap();
    sync(home, &RecordingRunner::default(), true).unwrap();
    assert!(std::fs::read_link(agents_skill(home, "ldtk-delete")).is_ok());
    assert!(external.join("SKILL.md").exists());
    assert!(claude_skills(home)
        .join("ldtk-delete")
        .join("SKILL.md")
        .exists());
}

/// Plain files and names with a cmd metacharacter are warned about and left in place.
#[test]
fn files_and_unsafe_names_are_skipped() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    write(&claude_skills(home).join("notes.txt"), "x");
    skill(home, CLAUDE_DIR, "a&b");
    sync(home, &RecordingRunner::default(), true).unwrap();
    assert!(claude_skills(home).join("notes.txt").exists());
    assert!(claude_skills(home).join("a&b").join("SKILL.md").exists());
    assert!(!agents_skill(home, "a&b").exists());
    let report = sync(home, &RecordingRunner::default(), false).unwrap();
    assert_eq!(report.warnings.len(), 3);
}

/// Without `mcp.json`, it is seeded from the Claude servers and nothing is re-added.
#[test]
fn seeds_mcp_json_from_claude_json() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    claude_json(home, &servers());
    let runner = RecordingRunner::default();
    sync(home, &runner, true).unwrap();
    let seeded = read_servers(&home.join(AGENTS_DIR).join(MCP_FILE))
        .unwrap()
        .unwrap();
    assert_eq!(seeded, servers());
    assert!(runner.calls.lock().unwrap().is_empty());
}

/// A seed never overwrites a file that appeared since the plan.
#[test]
fn seed_refuses_to_overwrite() {
    let home = tempfile::tempdir().unwrap();
    let source = home.path().join(AGENTS_DIR).join(MCP_FILE);
    write(&source, "keep");
    let plan = McpPlan {
        seed: Some((source.clone(), "new".into())),
        ..McpPlan::default()
    };
    let mut report = SharedReport::default();
    let runner = RecordingRunner::default();
    assert!(apply_mcp(home.path(), &runner, &plan, &mut report).is_err());
    assert_eq!(std::fs::read_to_string(source).unwrap(), "keep");
}

/// A read error other than not-found is propagated, not treated as an absent file.
#[test]
fn unreadable_source_is_an_error() {
    let home = tempfile::tempdir().unwrap();
    assert!(read_servers(home.path()).is_err());
}

/// Claude gets remove then add-json (JSON on stdin only) for changed servers.
#[test]
fn claude_json_goes_through_stdin() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    mcp_json(home);
    let mut current = servers();
    current.insert("stdio".into(), serde_json::json!({"command": "old"}));
    current.remove("web");
    current.remove("old");
    current.insert("extra".into(), serde_json::json!({"command": "e"}));
    claude_json(home, &current);
    let runner = RecordingRunner::default();
    let report = sync(home, &runner, true).unwrap();
    let calls = runner.calls.lock().unwrap();
    let count = |verb: &str| {
        calls
            .iter()
            .filter(|c| c.0.get(1).map(String::as_str) == Some(verb))
            .count()
    };
    assert_eq!(calls[0].0, vec!["--version"]);
    assert_eq!((count("remove"), count("add-json")), (1, 3));
    assert!(calls
        .iter()
        .all(|(args, _)| args.iter().all(|a| !a.contains(SECRET))));
    assert!(calls.iter().any(|(_, stdin)| stdin.contains(SECRET)));
    assert!(report.lines.iter().any(|l| l.contains("kept: extra")));
}

/// A failed add after a remove puts the previous value back.
#[test]
fn failed_add_restores_previous_value() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    mcp_json(home);
    let mut current = servers();
    current.insert("stdio".into(), serde_json::json!({"command": "previous"}));
    claude_json(home, &current);
    let runner = RecordingRunner {
        fail_when_stdin_contains: Some("npx".into()),
        ..RecordingRunner::default()
    };
    let report = sync(home, &runner, true).unwrap();
    let calls = runner.calls.lock().unwrap();
    assert!(calls.iter().any(|(_, stdin)| stdin.contains("previous")));
    assert!(report.warnings.iter().any(|w| w.contains("restored")));
}

/// A server name that could be read as an option is skipped.
#[test]
fn invalid_server_name_is_skipped() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let bad = serde_json::json!({ SERVERS_KEY: { "-x": {"command": "c"} } });
    write(&home.join(AGENTS_DIR).join(MCP_FILE), &bad.to_string());
    let runner = RecordingRunner::default();
    let report = sync(home, &runner, true).unwrap();
    assert!(runner.calls.lock().unwrap().is_empty());
    assert!(report.warnings.iter().any(|w| w.contains("invalid server")));
}

/// Antigravity keeps its other keys and servers, and the first backup is never replaced.
#[test]
fn antigravity_merges_and_keeps_first_backup() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    mcp_json(home);
    let agy = agy_file(home);
    write(
        &agy,
        r#"{"other":1,"mcpServers":{"mine":{"command":"m"},"stdio":{"command":"stale"}}}"#,
    );
    write(&agy.with_extension(AGY_BACKUP_EXTENSION), "first");
    let report = sync(home, &RecordingRunner::default(), true).unwrap();
    let root = read_root(&agy).unwrap().unwrap();
    assert_eq!(root["other"], 1);
    let written = read_servers(&agy).unwrap().unwrap();
    assert_eq!(written["mine"]["command"], "m");
    assert_eq!(written["stdio"]["command"], "npx");
    assert!(report.lines.iter().any(|l| l.contains("kept: mine")));
    let backup = agy.with_extension(AGY_BACKUP_EXTENSION);
    assert_eq!(std::fs::read_to_string(backup).unwrap(), "first");
}

/// An unparsable Antigravity file aborts before any skill is moved and is not overwritten.
#[test]
fn bad_antigravity_file_aborts_before_changes() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    skill(home, CLAUDE_DIR, "mine");
    mcp_json(home);
    write(&agy_file(home), "{not json");
    assert!(sync(home, &RecordingRunner::default(), true).is_err());
    assert!(claude_skills(home).join("mine").join("SKILL.md").exists());
    assert_eq!(
        std::fs::read_to_string(agy_file(home)).unwrap(),
        "{not json"
    );
}

/// A missing `claude` program is skipped with a warning.
#[test]
fn unrunnable_claude_is_skipped() {
    let home = tempfile::tempdir().unwrap();
    mcp_json(home.path());
    let failing = ScriptedProcessRunner::new().with_output(ScriptedOutput {
        status_code: 1,
        ..ScriptedOutput::default()
    });
    let report = sync(home.path(), &failing, true).unwrap();
    assert!(report.warnings.iter().any(|w| w.contains("not runnable")));
}

fn instructions_home(source: &str) -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    write(&home.path().join(AGENTS_DIR).join(AGENTS_FILE), source);
    home
}

/// The Antigravity copy gets the header; a Claude file lacking the import is warned about.
#[test]
fn instructions_are_copied_with_header_and_claude_import_is_checked() {
    let home = instructions_home("rules");
    let home = home.path();
    let runner = RecordingRunner::default();
    let report = sync(home, &runner, true).unwrap();
    let copy = std::fs::read_to_string(home.join(GEMINI_DIR).join(AGENTS_FILE)).unwrap();
    assert_eq!(copy, format!("{GENERATED_HEADER}\n\nrules"));
    assert!(report.warnings.iter().any(|w| w.contains(CLAUDE_IMPORT)));
    write(
        &home.join(CLAUDE_DIR).join(CLAUDE_MD),
        &format!("x\n{CLAUDE_IMPORT}\n"),
    );
    let second = sync(home, &runner, true).unwrap();
    assert!(second.warnings.iter().all(|w| !w.contains(CLAUDE_IMPORT)));
    assert!(second.lines.iter().any(|l| l.contains("up to date")));
}

/// A generated copy is refreshed, a hand-written one is left alone.
#[test]
fn instructions_never_overwrite_a_hand_written_file() {
    let home = instructions_home("new");
    let home = home.path();
    let dest = home.join(GEMINI_DIR).join(AGENTS_FILE);
    write(&dest, &format!("{GENERATED_HEADER}\n\nold"));
    sync(home, &RecordingRunner::default(), true).unwrap();
    assert!(std::fs::read_to_string(&dest).unwrap().ends_with("new"));
    write(&dest, "mine");
    let report = sync(home, &RecordingRunner::default(), true).unwrap();
    assert_eq!(std::fs::read_to_string(&dest).unwrap(), "mine");
    assert!(report.warnings.iter().any(|w| w.contains("not generated")));
}

/// Without a source, nothing is written and nothing is said.
#[test]
fn missing_instructions_source_is_silent() {
    let home = tempfile::tempdir().unwrap();
    let report = sync(home.path(), &RecordingRunner::default(), true).unwrap();
    assert!(report
        .lines
        .iter()
        .chain(&report.warnings)
        .all(|l| !l.contains("instructions")));
    assert!(!home.path().join(GEMINI_DIR).exists());
}
