use super::*;
use crate::models::enums::provider_origin::ProviderOrigin;

const PROVIDER_ID: &str = "bare";
const SAFE_ID: &str = "6f1d1b52-0f34-4c63-9a57-1d2a3c4b5e60.v2_a";
const UNSAFE_IDS: [&str; 4] = ["", "-leading", "has space", "x\" & calc"];
const LONG_ID_CHARS: usize = 65;

struct Bare;

impl AgentProvider for Bare {
    fn id(&self) -> &str {
        PROVIDER_ID
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }

    fn start(&self, _spec: AgentSpec) -> Result<AgentHandle, AgentError> {
        Err(AgentError::UnknownProvider {
            name: PROVIDER_ID.to_string(),
            origin: ProviderOrigin::Stage,
        })
    }
}

/// A provider that declares nothing takes the safe defaults: no subscription, no legacy key, no
/// login probe and no external transcript.
#[test]
fn a_bare_provider_has_the_neutral_defaults() {
    assert!(!Bare.on_subscription());
    assert!(!Bare.legacy_session_key());
    assert!(Bare.login_probe().is_none());
    assert!(matches!(
        Bare.find_external_session(Path::new("."), ".", SAFE_ID),
        Err(AgentError::UnsupportedExternalSession)
    ));
}

/// The default session id check keeps an id safe in a command line.
#[test]
fn the_default_session_id_check_refuses_what_is_unsafe_in_a_command_line() {
    assert!(Bare.validate_session_id(SAFE_ID).is_ok());
    for unsafe_id in UNSAFE_IDS {
        assert!(matches!(
            Bare.validate_session_id(unsafe_id),
            Err(AgentError::InvalidSessionId(_))
        ));
    }
    assert!(Bare
        .validate_session_id(&"a".repeat(LONG_ID_CHARS))
        .is_err());
}
