use super::*;

const REFUSAL_REASON: &str = "graphify_bin must be a bare program name";
const MISSING_REASON: &str = "graphify CLI not found";
const OTHER_REASON: &str = "graphify exited with status 1";

/// A containment refusal is surfaced as the init-failing reason.
#[test]
fn containment_refusal_returns_reason() {
    let state =
        KnowledgeGraphState::failed_with_kind(REFUSAL_REASON, KgFailureKind::ContainmentRefused);
    assert_eq!(state.containment_refusal().as_deref(), Some(REFUSAL_REASON));
}

/// A missing binary stays non-blocking even when its text names a setting.
#[test]
fn binary_missing_is_not_a_refusal() {
    let state = KnowledgeGraphState::failed_with_kind(MISSING_REASON, KgFailureKind::BinaryMissing);
    assert_eq!(state.containment_refusal(), None);
}

/// Untyped failures and non-failed states never refuse.
#[test]
fn other_and_non_failed_states_are_not_refusals() {
    assert_eq!(
        KnowledgeGraphState::failed(OTHER_REASON).containment_refusal(),
        None
    );
    let mut skipped = KnowledgeGraphState::skipped(REFUSAL_REASON);
    skipped.failure_kind = Some(KgFailureKind::ContainmentRefused);
    assert_eq!(skipped.containment_refusal(), None);
}

/// A state without a failure kind serializes without the key and still deserializes.
#[test]
fn failure_kind_is_omitted_when_absent() {
    let json = serde_json::to_string(&KnowledgeGraphState::failed(OTHER_REASON)).unwrap();
    assert!(!json.contains("failure_kind"));
    let back: KnowledgeGraphState = serde_json::from_str(&json).unwrap();
    assert_eq!(back.failure_kind, None);
}

struct HangingGraphify;

impl crate::process_runner::ProcessRunner for HangingGraphify {
    fn output(&self, _spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        Err(std::io::Error::other(
            "graphify must be spawned under a time limit",
        ))
    }

    fn spawn(
        &self,
        _spec: &ProcessSpec,
    ) -> std::io::Result<Box<dyn crate::process_runner::SpawnedChild>> {
        Ok(Box::new(HangingChild))
    }
}

struct HangingChild;

impl crate::process_runner::SpawnedChild for HangingChild {
    fn take_stdout(&mut self) -> Option<Box<dyn std::io::Read + Send>> {
        None
    }

    fn take_stdin(&mut self) -> Option<Box<dyn std::io::Write + Send>> {
        None
    }

    fn id(&self) -> Option<u32> {
        None
    }

    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(-1)
    }

    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        Ok(None)
    }

    fn kill(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_graphify_past_its_limit_is_stopped_and_reported() {
    let state = run_graphify(
        &Some(std::path::PathBuf::from("graphify")),
        std::path::Path::new("."),
        std::path::Path::new("graphify-out"),
        true,
        &[],
        &crate::clock::SystemClock,
        &HangingGraphify,
        std::time::Duration::ZERO,
    );
    assert_eq!(state.failure_kind, Some(KgFailureKind::TimedOut));
}
