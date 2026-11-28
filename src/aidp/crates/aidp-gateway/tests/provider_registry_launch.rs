//! A launch resolves its provider through the runner registry only: a provider registered under
//! an id keeps precedence, and a runner added with one registration launches with no engine change.

use std::sync::Arc;
use std::time::Duration;

use aidp_agents::{AgentProvider, ProviderRunner};
use aidp_gateway::models::enums::SessionStatus;
use aidp_gateway::models::RunnerRegistration;
use aidp_gateway::provider_registry::RunnerRegistry;
use aidp_testkit::fake_provider::FakeProvider;
use aidp_testkit::fake_provider_script::FakeScript;

use crate::common_scripted::held_runner::{HeldRunner, HeldScript};
use crate::common_scripted::session_stack::SessionStack;

const NEW_RUNNER_PROVIDERS: &str = include_str!("fixtures/provider_registry/new_runner.json");
const NEW_RUNNER_ID: &str = "zed";
const NEW_RUNNER_PROGRAM: &str = "zed-cli";
const BUILTIN_ID: &str = "claude";
const REPLY: &str = "the fake runner answered";
const PROMPT: &str = "go";

fn silent_runner() -> Arc<HeldRunner> {
    Arc::new(HeldRunner::new(vec![HeldScript::held("")]))
}

fn fake_registration(provider: Arc<FakeProvider>) -> RunnerRegistration {
    RunnerRegistration {
        runner: ProviderRunner::Gemini,
        default_id: None,
        program: NEW_RUNNER_PROGRAM,
        factory: Arc::new(move |_build| provider.clone() as Arc<dyn AgentProvider>),
        command: Arc::new(|_spec| Ok(std::process::Command::new(NEW_RUNNER_PROGRAM))),
    }
}

#[test]
fn a_provider_registered_under_an_id_takes_precedence_over_the_registry() {
    let runner = silent_runner();
    let stack = SessionStack::new("registry_precedence", runner.clone(), None);
    let provider = Arc::new(FakeProvider::new(FakeScript::new().text(REPLY)));
    let manager = stack
        .manager
        .clone()
        .with_provider(BUILTIN_ID, provider.clone());
    let record = stack.start(stack.request(PROMPT, false));
    stack.wait_for(&record.id, "the fake provider to finish", |record| {
        record.status == SessionStatus::Done
    });
    assert_eq!(provider.launched().len(), 1);
    assert!(runner.specs.lock().unwrap().is_empty());
    assert_eq!(
        manager.get(&record.id).unwrap().last_text.as_deref(),
        Some(REPLY)
    );
}

#[test]
fn one_registration_launches_a_session_on_a_new_runner() {
    let runner = silent_runner();
    let stack = SessionStack::new(
        "registry_new_runner",
        runner.clone(),
        Some(NEW_RUNNER_PROVIDERS),
    );
    let provider = Arc::new(FakeProvider::new(
        FakeScript::new()
            .text(REPLY)
            .delay(Duration::from_millis(1)),
    ));
    stack
        .manager
        .clone()
        .with_registry(RunnerRegistry::builtin().register(fake_registration(provider.clone())));
    let mut request = stack.request(PROMPT, false);
    request.provider = Some(NEW_RUNNER_ID.to_string());
    let record = stack.start(request);
    assert_eq!(record.provider.as_deref(), Some(NEW_RUNNER_ID));
    stack.wait_for(&record.id, "the new runner to finish", |record| {
        record.status == SessionStatus::Done
    });
    assert_eq!(provider.launched().len(), 1);
    assert!(provider.launched()[0].prompt.contains(PROMPT));
    assert!(runner.specs.lock().unwrap().is_empty());
}
