//! Provider-neutral agent runtime contract: trait, events, config and resolution.

pub mod config;
pub mod handle;
pub mod identifier;
pub mod models;
pub mod output_text;
pub mod provider;
pub mod redact;
pub mod resolve;
pub mod routing;
pub mod tier;

pub use config::{ProvidersConfig, PROVIDERS_KEY, PROVIDER_VERSION_ARG};
pub use handle::{AgentControl, AgentHandle};
pub use models::agent_answer::AgentAnswer;
pub use models::agent_image::AgentImage;
pub use models::agent_spec::AgentSpec;
pub use models::agent_task::AgentTask;
pub use models::capabilities::Capabilities;
pub use models::completion_request::CompletionRequest;
pub use models::enums::agent_error::AgentError;
pub use models::enums::agent_event::AgentEvent;
pub use models::enums::agent_task_status::AgentTaskStatus;
pub use models::enums::exit_reason::ExitReason;
pub use models::enums::mcp_transport::McpTransport;
pub use models::enums::permission_mode::PermissionMode;
pub use models::enums::permission_policy::PermissionPolicy;
pub use models::enums::provider_origin::ProviderOrigin;
pub use models::enums::provider_runner::ProviderRunner;
pub use models::enums::route_kind::RouteKind;
pub use models::enums::unenforced_rules::UnenforcedRules;
pub use models::external_session::ExternalSession;
pub use models::external_session_summary::ExternalSessionSummary;
pub use models::mcp_configuration::McpConfiguration;
pub use models::mcp_server_config::McpServerConfig;
pub use models::probe_command::ProbeCommand;
pub use models::provider_availability::ProviderAvailability;
pub use models::provider_entry::ProviderEntry;
pub use models::provider_layout::ProviderLayout;
pub use models::provider_quota::{
    parse_reset_time, ProviderQuota, QuotaGroup, QuotaReport, QuotaUsage, QuotaWindow,
};
pub use models::provider_signals::ProviderSignals;
pub use models::rate_limit_window::RateLimitWindow;
pub use models::rate_window_signal::RateWindowSignal;
pub use models::resolve_request::ResolveRequest;
pub use models::route_request::RouteRequest;
pub use models::routing_config::RoutingConfig;
pub use models::routing_decision::RoutingDecision;
pub use models::token_usage::TokenUsage;
pub use output_text::output_text;
pub use provider::AgentProvider;
pub use resolve::{resolve_provider, Resolved};
pub use routing::{has_quota_marker, resolve_routed, resolve_screened, route, route_screened};
pub use tier::{canonical_models, canonical_tier, claude_alias};
