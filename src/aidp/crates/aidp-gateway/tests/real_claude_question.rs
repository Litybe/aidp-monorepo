//! Opt-in end-to-end check of the question loop against the real `claude` CLI (haiku, a few cents):
//! `cargo nextest run -p aidp-gateway --test integration --run-ignored only -E 'test(real_claude)'`.
//! Ignored by default, so no default run spawns `claude`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use aidp_gateway::bus::Bus;
use aidp_gateway::projects::Projects;
use aidp_gateway::sessions::{Launch, SessionManager, StartRequest};
use aidp_testkit::TempWorkspace;

const PROMPT: &str = "Ask me TWO questions in a single AskUserQuestion call: (1) which colour, red or blue (single choice); (2) which fruits, apple, pear, plum (multiSelect true). Then reply with one line: the colour and the fruits I chose.";
const WAIT: Duration = Duration::from_secs(120);

fn wait_for<T>(mut probe: impl FnMut() -> Option<T>, what: &str) -> T {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(found) = probe() {
            return found;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(250));
    }
}

#[test]
#[ignore = "calls the real claude CLI"]
fn real_claude_question_is_detected_answered_and_the_agent_continues() {
    let workspace = TempWorkspace::new("real_claude_question");
    let state = workspace.child("state");
    std::fs::create_dir_all(&state).unwrap();
    let project_dir = workspace.child("project");
    std::fs::create_dir_all(&project_dir).unwrap();
    let projects = Arc::new(Projects::load(&state));
    let project = projects.add(project_dir.to_str().unwrap());
    let manager = SessionManager::load(&state, Arc::new(Bus::new()), projects);
    let launch = manager
        .start(StartRequest {
            project_id: project.id.clone(),
            engine: Some("prompt".to_string()),
            prompt: Some(PROMPT.to_string()),
            permission_mode: Some("bypassPermissions".to_string()),
            model: Some("haiku".to_string()),
            // A stage session of a native run: it may ask its owner.
            env: [("AIDP_RUN".to_string(), "real-claude-question".to_string())].into(),
            ..StartRequest::default()
        })
        .unwrap();
    let Launch::Started(record) = launch else {
        panic!("expected an immediate launch");
    };
    let id = record.id.clone();
    let pending = wait_for(
        || manager.get(&id).and_then(|record| record.pending_question),
        "pendingQuestion",
    );
    let questions = pending.questions.as_array().unwrap();
    assert_eq!(questions.len(), 2, "{questions:?}");
    let answers: serde_json::Map<String, serde_json::Value> = questions
        .iter()
        .map(|question| {
            let labels: Vec<&str> = question["options"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|option| option["label"].as_str())
                .collect();
            let answer = if question["multiSelect"] == true {
                serde_json::json!([labels[0], labels[1]])
            } else {
                serde_json::json!(labels[1])
            };
            (
                question["question"].as_str().unwrap().to_string(),
                serde_json::json!({ "answer": answer }),
            )
        })
        .collect();
    manager
        .reply(&id, &serde_json::json!({ "answers": answers }))
        .unwrap();
    let texts = wait_for(
        || {
            let events = manager.events(&id);
            let replied = events
                .iter()
                .position(|event| event["kind"] == "user_reply")?;
            let texts: Vec<String> = events[replied..]
                .iter()
                .filter(|event| event["kind"] == "text")
                .filter_map(|event| event["text"].as_str().map(str::to_string))
                .collect();
            texts.iter().any(|text| text.len() > 3).then_some(texts)
        },
        "the agent's final text",
    );
    eprintln!("agent said: {texts:?}");
    assert!(manager.get(&id).unwrap().pending_question.is_none());
    manager.cancel(&id).unwrap();
}
