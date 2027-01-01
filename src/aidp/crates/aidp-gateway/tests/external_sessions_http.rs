//! `GET /api/external-sessions` and `/api/projects/:id/external-sessions`, plus their `claude-sessions` aliases, over a fixture home.

use aidp_gateway::http::{serve_on, HttpConfig};
use aidp_testkit::{EnvGuard, TempWorkspace};
use serde_json::{json, Value};
use std::fs;
use std::net::TcpListener;
use std::path::Path;
use std::time::{Duration, SystemTime};

const HOME_ENVS: [&str; 2] = ["HOME", "USERPROFILE"];
const APP_DATA_ENVS: [&str; 2] = ["APPDATA", "LOCALAPPDATA"];
const OLD_SECONDS: u64 = 1_000_000;
const NEW_SECONDS: u64 = 2_000_000;
const OLD_MODIFIED: &str = "1970-01-12T13:46:40.000Z";
const NEW_MODIFIED: &str = "1970-01-24T03:33:20.000Z";
const COST_LINE: &str = "{\"type\":\"cost-state\",\"totalCostUSD\":1.5,\"modelUsage\":{\"small\":{\"costUSD\":0.1},\"big\":{\"costUSD\":1.4}}}\n";

fn slug(path: &str) -> String {
    path.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

fn head_line(cwd: &str, entrypoint: &str, text: &str) -> String {
    let cwd = json!(cwd);
    format!(
        "{{\"type\":\"user\",\"isSidechain\":false,\"cwd\":{cwd},\"gitBranch\":\"main\",\"timestamp\":\"2026-01-02T03:04:05Z\",\"entrypoint\":\"{entrypoint}\",\"message\":{{\"role\":\"user\",\"content\":\"{text}\"}}}}\n"
    )
}

fn write_transcript(home: &Path, project: &str, id: &str, body: &str, seconds: u64) {
    let dir = home.join(".claude").join("projects").join(slug(project));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{id}.jsonl"));
    fs::write(&file, body).unwrap();
    fs::File::options()
        .write(true)
        .open(file)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
        .unwrap();
}

fn get(port: u16, path: &str) -> Value {
    ureq::get(&format!("http://127.0.0.1:{port}{path}"))
        .call()
        .unwrap()
        .into_json()
        .unwrap()
}

#[test]
fn claude_sessions_json_is_pinned_for_a_fixture_home() {
    let home = TempWorkspace::new("ext-home");
    let state = TempWorkspace::new("ext-state");
    let repo = state.path().join("repo");
    fs::create_dir_all(&repo).unwrap();
    let project = repo.to_string_lossy().to_string();
    let other = "/elsewhere/beta";
    write_transcript(
        home.path(),
        &project,
        "old",
        &head_line(&project, "cli", "first"),
        OLD_SECONDS,
    );
    let desktop = format!(
        "{}{COST_LINE}",
        head_line(other, "claude-desktop", "second")
    );
    write_transcript(home.path(), other, "new", &desktop, NEW_SECONDS);
    let headless = head_line(other, "sdk-cli", "hidden");
    write_transcript(home.path(), other, "headless", &headless, NEW_SECONDS);
    let home_path = home.path().to_string_lossy().to_string();
    // Sessions under the app-data folders are hidden, and the Windows temp dir is one of them.
    let app_data = home.child("app-data").to_string_lossy().to_string();
    let mut env = HOME_ENVS
        .map(|name| (name, Some(home_path.as_str())))
        .to_vec();
    env.extend(APP_DATA_ENVS.map(|name| (name, Some(app_data.as_str()))));
    env.push(("AIDP_CLAUDE_PROJECTS_DIR", None));
    let _env = EnvGuard::with(&env);
    fs::write(state.path().join(".defaults-seeded"), "").unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = serve_on(
        listener,
        HttpConfig {
            state_dir: state.path().to_path_buf(),
            vault_root: Default::default(),
            hook_token: "hook-secret".to_string(),
            ui_token: "ui-secret".to_string(),
            read_only: false,
            allowed_origins: vec![],
        },
    )
    .unwrap();
    let registered = ureq::post(&format!("http://127.0.0.1:{port}/api/projects"))
        .send_json(json!({ "path": project }))
        .unwrap()
        .into_json::<Value>()
        .unwrap();
    let id = registered["id"].as_str().unwrap().to_string();

    assert_eq!(
        get(port, "/api/claude-sessions"),
        json!([
            {
                "id": "new",
                "provider": "claude",
                "cwd": other,
                "gitBranch": "main",
                "firstPrompt": "second",
                "started": "2026-01-02T03:04:05Z",
                "modified": NEW_MODIFIED,
                "entrypoint": "claude-desktop",
                "costUsd": 1.5,
                "model": "big"
            },
            {
                "id": "old",
                "provider": "claude",
                "cwd": project,
                "gitBranch": "main",
                "firstPrompt": "first",
                "started": "2026-01-02T03:04:05Z",
                "modified": OLD_MODIFIED,
                "entrypoint": "cli",
                "costUsd": null,
                "model": null
            }
        ])
    );
    assert_eq!(
        get(port, &format!("/api/projects/{id}/claude-sessions")),
        json!([{ "id": "old", "firstPrompt": "first", "modified": OLD_MODIFIED, "provider": "claude" }])
    );
    for neutral in [
        "/api/external-sessions".to_string(),
        format!("/api/projects/{id}/external-sessions"),
    ] {
        let legacy = neutral.replace("external-sessions", "claude-sessions");
        assert_eq!(get(port, &neutral), get(port, &legacy));
    }
    handle.stop();
}

#[test]
fn provider_session_history_serves_neutral_events() {
    let home = TempWorkspace::new("hist-home");
    let state = TempWorkspace::new("hist-state");
    let project = state.path().join("repo").to_string_lossy().to_string();
    let body = "{\"type\":\"user\",\"message\":{\"content\":\"hi\"}}\n{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"yo\"}]}}\n";
    write_transcript(home.path(), &project, "abc", body, OLD_SECONDS);
    let home_path = home.path().to_string_lossy().to_string();
    let mut env = HOME_ENVS
        .map(|name| (name, Some(home_path.as_str())))
        .to_vec();
    env.push(("AIDP_CLAUDE_PROJECTS_DIR", None));
    let _env = EnvGuard::with(&env);
    fs::write(state.path().join(".defaults-seeded"), "").unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = serve_on(
        listener,
        HttpConfig {
            state_dir: state.path().to_path_buf(),
            vault_root: Default::default(),
            hook_token: "hook-secret".to_string(),
            ui_token: "ui-secret".to_string(),
            read_only: false,
            allowed_origins: vec![],
        },
    )
    .unwrap();
    ureq::post(&format!("http://127.0.0.1:{port}/api/projects"))
        .send_json(json!({ "path": project }))
        .unwrap();
    let elsewhere = state
        .path()
        .join("elsewhere")
        .to_string_lossy()
        .replace(char::from(92), "%5C")
        .replace(':', "%3A")
        .replace('/', "%2F");
    let outside = ureq::get(&format!(
        "http://127.0.0.1:{port}/api/provider-sessions/claude/abc/history?cwd={elsewhere}"
    ))
    .call();
    assert!(matches!(outside, Err(ureq::Error::Status(404, _))));
    let cwd = project
        .replace(char::from(92), "%5C")
        .replace(':', "%3A")
        .replace('/', "%2F");
    let reply = get(
        port,
        &format!("/api/provider-sessions/claude/abc/history?cwd={cwd}"),
    );
    let kinds: Vec<&str> = reply["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| event["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["user_message", "text", "turn_end"]);
    handle.stop();
}
