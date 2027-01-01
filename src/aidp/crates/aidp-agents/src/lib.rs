//! Provider-neutral agent runtime contract: trait, events, config and resolution.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

pub mod config;
pub(crate) mod handle;
pub mod identifier;
pub mod model_catalog;
pub mod models;
pub mod output_text;
pub(crate) mod provider;
pub mod redact;
pub mod resolve;
pub mod routing;
pub mod session_event;
mod session_id_message;
pub(crate) mod tier;

pub use crate::models::providers_config::ProvidersConfig;
pub use crate::models::resolved::Resolved;
pub use handle::AgentControl;
pub use models::agent_answer::AgentAnswer;
pub use models::agent_image::AgentImage;
pub use models::agent_task::AgentTask;
pub use models::capabilities::Capabilities;
pub use models::completion_request::CompletionRequest;
pub use models::enums::agent_event::AgentEvent;
pub use models::enums::agent_task_status::AgentTaskStatus;
pub use models::enums::exit_reason::ExitReason;
pub use models::enums::mcp_transport::McpTransport;
pub use models::enums::permission_policy::PermissionPolicy;
pub use models::enums::provider_origin::ProviderOrigin;
pub use models::enums::provider_runner::ProviderRunner;
pub use models::enums::route_kind::RouteKind;
pub use models::enums::unenforced_rules::UnenforcedRules;
pub use models::external_session::ExternalSession;
pub use models::external_session_summary::ExternalSessionSummary;
pub use models::interactive_command::InteractiveCommand;
pub use models::interactive_request::InteractiveRequest;
pub use models::mcp_server_config::McpServerConfig;
pub use models::owned_session::OwnedSession;
pub use models::probe_command::ProbeCommand;
pub use models::provider_availability::ProviderAvailability;
pub use models::provider_entry::ProviderEntry;
pub use models::provider_layout::ProviderLayout;
pub use models::provider_quota::{
    parse_reset_time, ProviderQuota, QuotaGroup, QuotaReport, QuotaUsage, QuotaWindow,
};
pub use models::provider_signals::ProviderSignals;
pub use models::quota_subscription::QuotaSubscription;
pub use models::rate_window_signal::RateWindowSignal;
pub use models::resolve_request::ResolveRequest;
pub use models::route_request::RouteRequest;
pub use models::routing_config::RoutingConfig;
pub use models::routing_decision::RoutingDecision;
pub use models::voice_support::{VoiceSetupReport, VoiceSupport};
pub use provider::AgentProvider;
pub use tier::{canonical_models, canonical_tier, claude_alias};

#[cfg(test)]
#[path = "../tests/unit/enum_labels_tests.rs"]
mod enum_labels_tests;
