//! Provider-neutral agent runtime contract: trait, events, config and resolution.

pub mod config;
pub mod handle;
pub mod models;
pub mod provider;
pub mod resolve;
pub mod routing;

pub use config::{ProvidersConfig, PROVIDERS_KEY, PROVIDER_VERSION_ARG};
pub use handle::{AgentControl, AgentHandle};
pub use models::agent_spec::AgentSpec;
pub use models::capabilities::Capabilities;
pub use models::enums::agent_error::AgentError;
pub use models::enums::agent_event::AgentEvent;
pub use models::enums::exit_reason::ExitReason;
pub use models::enums::gemini_approval_mode::GeminiApprovalMode;
pub use models::enums::mcp_transport::McpTransport;
pub use models::enums::permission_policy::PermissionPolicy;
pub use models::enums::provider_origin::ProviderOrigin;
pub use models::enums::provider_runner::ProviderRunner;
pub use models::enums::route_kind::RouteKind;
pub use models::enums::unenforced_rules::UnenforcedRules;
pub use models::mcp_configuration::McpConfiguration;
pub use models::mcp_server_config::McpServerConfig;
pub use models::provider_availability::ProviderAvailability;
pub use models::provider_entry::ProviderEntry;
pub use models::provider_signals::ProviderSignals;
pub use models::rate_window_signal::RateWindowSignal;
pub use models::resolve_request::ResolveRequest;
pub use models::route_request::RouteRequest;
pub use models::routing_config::RoutingConfig;
pub use models::routing_decision::RoutingDecision;
pub use models::token_usage::TokenUsage;
pub use provider::AgentProvider;
pub use resolve::{resolve_provider, Resolved};
pub use routing::{is_quota_error, resolve_routed, route};
