use std::path::Path;
use std::time::Duration;

use aidp_agents::{
    models::{agent_spec::AgentSpec, enums::permission_mode::PermissionMode},
    AgentEvent, ProvidersConfig,
};
use aidp_testkit::models::fake_script::FakeScript;
use aidp_testkit::FakeProvider;

use super::{delegated_launch, output_tail, parse_mode, persona_body, run_delegated};
use crate::models::delegation_request::DelegationRequest;

const PROVIDERS: &str = include_str!("../fixtures/agent_delegation/providers.json");
const WORKER: &str = include_str!("../fixtures/agent_delegation/worker.md");
const ALIAS_PROVIDER: &str = "free";
const NO_RUNNER_PROVIDER: &str = "other";
const UNKNOWN_PROVIDER: &str = "ghost";
const TIER: &str = "sonnet";
const UNMAPPED_TIER: &str = "haiku";
const MAPPED_MODEL: &str = "auto:coding";
const PERSONA: &str = "You are the worker.\nStay in scope.\n";
const PLAIN_PERSONA: &str = "No front matter here.\n";
const TIMEOUT: Duration = Duration::from_secs(5);

fn config() -> ProvidersConfig {
    let json: serde_json::Value = serde_json::from_str(PROVIDERS).unwrap();
    ProvidersConfig::from_config_json(&json).unwrap()
}

fn turn(is_error: bool, result: &str) -> AgentEvent {
    AgentEvent::TurnEnded {
        is_error,
        subtype: None,
        result: result.to_string(),
        cost_usd: None,
        usage: None,
        duration_ms: None,
    }
}

fn spec() -> AgentSpec {
    AgentSpec::default()
}

/// An alias yields its provider id, its mapped model, the mode and the persona, headless.
#[test]
fn alias_launch_carries_the_mapped_model_mode_and_persona() {
    let (provider, spec) = delegated_launch(
        &config(),
        &DelegationRequest {
            provider: ALIAS_PROVIDER,
            tier: TIER,
            permission_mode: PermissionMode::AcceptEdits,
            persona: Some(PERSONA),
            work_dir: Path::new("."),
        },
    )
    .unwrap();
    assert_eq!(provider.id(), ALIAS_PROVIDER);
    assert_eq!(spec.model.as_deref(), Some(MAPPED_MODEL));
    assert_eq!(spec.permission_mode, PermissionMode::AcceptEdits);
    assert_eq!(spec.persona.as_deref(), Some(PERSONA));
    assert!(spec.headless);
}

/// A tier the provider does not map is passed unchanged.
#[test]
fn unmapped_tier_is_passed_unchanged() {
    let (_, spec) = delegated_launch(
        &config(),
        &DelegationRequest {
            provider: ALIAS_PROVIDER,
            tier: UNMAPPED_TIER,
            permission_mode: PermissionMode::AcceptEdits,
            persona: None,
            work_dir: Path::new("."),
        },
    )
    .unwrap();
    assert_eq!(spec.model.as_deref(), Some(UNMAPPED_TIER));
    assert_eq!(spec.persona, None);
}

/// An entry with no runner, an unknown provider and an unknown mode are refused, naming themselves.
#[test]
fn unusable_provider_or_mode_is_refused() {
    for provider in [NO_RUNNER_PROVIDER, UNKNOWN_PROVIDER] {
        let error = delegated_launch(
            &config(),
            &DelegationRequest {
                provider,
                tier: TIER,
                permission_mode: PermissionMode::AcceptEdits,
                persona: None,
                work_dir: Path::new("."),
            },
        )
        .err()
        .unwrap();
        assert!(error.to_string().contains(provider), "{error}");
    }
    let error = parse_mode("nope").err().unwrap();
    assert!(error.to_string().contains("nope"));
}

/// The front matter of an agent file is dropped; a file without one is kept whole.
#[test]
fn persona_body_drops_the_front_matter() {
    assert_eq!(persona_body(WORKER), PERSONA);
    assert_eq!(persona_body(PLAIN_PERSONA), PLAIN_PERSONA);
}

/// The reply is the result of the first turn; the task reaches the agent.
#[test]
fn delegated_run_returns_the_reply_of_the_first_turn() {
    let provider = FakeProvider::new(FakeScript::new().emit(turn(false, "all done")));
    let reply = run_delegated(&provider, spec(), "do it", TIMEOUT).unwrap();
    assert_eq!(reply, "all done");
}

/// An empty result falls back to the text the agent wrote.
#[test]
fn empty_result_falls_back_to_the_written_text() {
    let script = FakeScript::new()
        .text("written ")
        .text("reply")
        .emit(turn(false, ""));
    let reply = run_delegated(&FakeProvider::new(script), spec(), "do it", TIMEOUT).unwrap();
    assert_eq!(reply, "written reply");
}

/// A failed turn is an error carrying the tail of its text.
#[test]
fn failed_turn_is_an_error_with_its_tail() {
    let script = FakeScript::new().emit(turn(true, "rate limited"));
    let error = run_delegated(&FakeProvider::new(script), spec(), "do it", TIMEOUT)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("failed") && error.contains("rate limited"),
        "{error}"
    );
}

/// An agent that exits before ending its turn is an error naming the exit.
#[test]
fn exit_before_the_turn_end_is_an_error() {
    let script = FakeScript::new().text("partial").exit_code(3);
    let error = run_delegated(&FakeProvider::new(script), spec(), "do it", TIMEOUT)
        .unwrap_err()
        .to_string();
    assert!(error.contains('3') && error.contains("partial"), "{error}");
}

/// An agent that does not finish in time is stopped and reported.
#[test]
fn slow_agent_times_out() {
    let script = FakeScript::new()
        .delay(Duration::from_secs(30))
        .emit(turn(false, "late"));
    let error = run_delegated(
        &FakeProvider::new(script),
        spec(),
        "do it",
        Duration::from_millis(300),
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("did not finish"), "{error}");
}

/// The failure tail keeps the last characters on character boundaries.
#[test]
fn output_tail_keeps_the_end() {
    let long = "é".repeat(700);
    assert_eq!(output_tail(&long).chars().count(), 600);
    assert_eq!(output_tail("  short \n"), "short");
}

struct CountingControl(std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl aidp_agents::AgentControl for CountingControl {
    fn cancel(&self) -> Result<(), aidp_agents::models::enums::agent_error::AgentError> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }

    fn reply_permission(
        &self,
        _id: &str,
        _allow: bool,
    ) -> Result<(), aidp_agents::models::enums::agent_error::AgentError> {
        Err(aidp_agents::models::enums::agent_error::AgentError::UnsupportedControl)
    }

    fn wait(
        &self,
    ) -> Result<aidp_agents::ExitReason, aidp_agents::models::enums::agent_error::AgentError> {
        Ok(aidp_agents::ExitReason::Cancelled)
    }
}

struct RefusingProvider(std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl aidp_agents::AgentProvider for RefusingProvider {
    fn id(&self) -> &str {
        "counting"
    }

    fn capabilities(&self) -> aidp_agents::Capabilities {
        aidp_agents::Capabilities::default()
    }

    fn start(
        &self,
        _spec: AgentSpec,
    ) -> Result<
        aidp_agents::models::agent_handle::AgentHandle,
        aidp_agents::models::enums::agent_error::AgentError,
    > {
        let (_sender, receiver) = std::sync::mpsc::channel();
        Ok(aidp_agents::models::agent_handle::AgentHandle::new(
            receiver,
            Box::new(CountingControl(self.0.clone())),
        ))
    }
}

/// New: an early error return (the task cannot be sent) still cancels the agent that was started.
#[test]
fn an_early_error_return_cancels_the_agent() {
    let cancels = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let provider = RefusingProvider(cancels.clone());
    let result = run_delegated(&provider, spec(), "do it", TIMEOUT);
    assert!(result.is_err());
    assert_eq!(cancels.load(std::sync::atomic::Ordering::SeqCst), 1);
}

/// New: a delegated launch the provider refuses fails before any agent starts.
#[test]
fn a_refused_spec_never_starts_an_agent() {
    struct Refuses(std::sync::Arc<std::sync::atomic::AtomicUsize>);
    impl aidp_agents::AgentProvider for Refuses {
        fn id(&self) -> &str {
            "refuses"
        }
        fn capabilities(&self) -> aidp_agents::Capabilities {
            aidp_agents::Capabilities::default()
        }
        fn validate_spec(
            &self,
            _spec: &AgentSpec,
        ) -> Result<(), aidp_agents::models::enums::agent_error::AgentError> {
            Err(aidp_agents::models::enums::agent_error::AgentError::Config(
                "no".to_string(),
            ))
        }
        fn start(
            &self,
            _spec: AgentSpec,
        ) -> Result<
            aidp_agents::models::agent_handle::AgentHandle,
            aidp_agents::models::enums::agent_error::AgentError,
        > {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Err(aidp_agents::models::enums::agent_error::AgentError::UnsupportedControl)
        }
    }
    let starts = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let error = run_delegated(&Refuses(starts.clone()), spec(), "do it", TIMEOUT)
        .unwrap_err()
        .to_string();
    assert!(error.contains("no"), "{error}");
    assert_eq!(starts.load(std::sync::atomic::Ordering::SeqCst), 0);
}

#[test]
fn persona_body_drops_front_matter_behind_a_byte_order_mark() {
    assert_eq!(persona_body("\u{feff}---\na: 1\n---\ntext\n"), "text\n");
}
