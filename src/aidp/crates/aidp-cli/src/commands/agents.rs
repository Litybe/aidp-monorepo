use crate::models::command_output::CommandOutput;
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{bail, Context};

use crate::args::agents::AgentsOp;
use crate::ctx::{agents_dir, Ctx};
use crate::models::agent_route_args::AgentRouteArgs;
use crate::models::agent_run_args::AgentRunArgs;
use crate::models::constants::agent_delegation::{
    AGENT_EXTENSION, DEFAULT_ROLE, EVENT_POLL_MS, FAILURE_TAIL_CHARS, REFUSES_LAUNCH,
};
use crate::models::delegation_request::DelegationRequest;
use crate::models::registered_agent::RegisteredAgent;
use crate::models::running_agent::RunningAgent;
use aidp_agents::models::constants::routing::AUTO_PROVIDER;
use aidp_agents::{
    models::{agent_spec::AgentSpec, enums::permission_mode::PermissionMode},
    resolve::resolve_provider,
    AgentEvent, AgentProvider, ProvidersConfig, ResolveRequest, RouteKind, RouteRequest,
    RoutingDecision,
};
use aidp_core::gateway_state_dir;
use aidp_util::text::split_frontmatter;

pub fn run(ctx: &Ctx, op: AgentsOp) -> anyhow::Result<CommandOutput> {
    match op {
        AgentsOp::List => list_agents(ctx),
        AgentsOp::Run {
            provider,
            agent,
            model,
            permission_mode,
            prompt,
            prompt_file,
            timeout_secs,
        } => run_task(
            ctx,
            AgentRunArgs {
                provider,
                agent,
                model,
                permission_mode,
                prompt,
                prompt_file,
                timeout_secs,
            },
        ),
        AgentsOp::Route {
            role,
            model,
            kind,
            template,
            stage,
            prompt,
            prompt_file,
        } => print_route(
            ctx,
            AgentRouteArgs {
                role,
                model,
                kind,
                template,
                stage,
                prompt,
                prompt_file,
            },
        ),
    }
}

fn run_task(ctx: &Ctx, args: AgentRunArgs) -> anyhow::Result<CommandOutput> {
    let AgentRunArgs {
        provider,
        agent,
        model,
        permission_mode,
        prompt,
        prompt_file,
        timeout_secs,
    } = args;
    let config = ctx.providers_config()?;
    let role = agent.clone().unwrap_or_else(|| DEFAULT_ROLE.to_string());
    let persona = agent.map(|name| read_persona(ctx, &name)).transpose()?;
    let task = read_task(prompt, prompt_file.as_deref())?;
    let mode = parse_mode(&permission_mode)?;
    let provider = if provider == AUTO_PROVIDER {
        let request = route_request(&role, &model, RouteKind::Delegation, None, None, &task);
        let screen = AgentSpec {
            permission_mode: mode,
            headless: true,
            ..AgentSpec::default()
        };
        let providers = aidp_gateway_sessions::builtin_providers::builtin_providers(
            aidp_gateway_sessions::builtin_providers::production_runner(),
            &config,
        );
        let refuses = |id: &str| {
            providers.get(id).and_then(|other| {
                other
                    .validate_spec(&screen)
                    .err()
                    .map(|error| format!("{REFUSES_LAUNCH}: {error}"))
            })
        };
        let decision = route_delegation(&config, &request, ctx.clock.now_ms(), &refuses);
        tracing::info!(
            rule = decision.rule,
            provider = decision.chosen,
            "auto provider chosen"
        );
        decision.chosen
    } else {
        provider
    };
    let (agent_provider, spec) = delegated_launch(
        &config,
        &DelegationRequest {
            provider: &provider,
            tier: &model,
            permission_mode: mode,
            persona: persona.as_deref(),
            work_dir: &ctx.cwd,
        },
    )?;
    for rule in agent_provider.unenforced_restrictions(&spec) {
        eprintln!("aidp: warning: {rule}");
    }
    let reply = run_delegated(
        agent_provider.as_ref(),
        spec,
        &task,
        Duration::from_secs(timeout_secs),
    )?;
    Ok(CommandOutput::text(reply.trim_end().to_string()))
}

fn print_route(ctx: &Ctx, args: AgentRouteArgs) -> anyhow::Result<CommandOutput> {
    let AgentRouteArgs {
        role,
        model,
        kind,
        template,
        stage,
        prompt,
        prompt_file,
    } = args;
    let config = ctx.providers_config()?;
    let text = match (prompt, prompt_file.as_deref()) {
        (Some(text), _) => text,
        (None, Some(path)) => std::fs::read_to_string(path)
            .with_context(|| format!("prompt file not readable: {}", path.display()))?,
        (None, None) => String::new(),
    };
    let request = route_request(
        &role,
        &model,
        kind,
        template.as_deref(),
        stage.as_deref(),
        &text,
    );
    let decision = aidp_gateway_sessions::routing::preview(
        gateway_state_dir().as_deref(),
        &config,
        &request,
        ctx.clock.now_ms(),
    );
    Ok(CommandOutput::text(serde_json::to_string_pretty(
        &decision,
    )?))
}

/// The matrix input of a launch described by its role, tier, kind, scope and text.
pub(crate) fn route_request(
    role: &str,
    tier: &str,
    kind: RouteKind,
    template: Option<&str>,
    stage: Option<&str>,
    text: &str,
) -> RouteRequest {
    RouteRequest {
        role: role.to_string(),
        tier: Some(tier.to_string()),
        kind,
        template: template.map(str::to_string),
        stage: stage.map(str::to_string),
        prompt_chars: text.chars().count(),
        text: text.to_string(),
    }
}

/// The decision for a delegated task: a preview, appended to the decision log of the gateway
/// state dir when this machine has one.
fn route_delegation(
    config: &ProvidersConfig,
    request: &RouteRequest,
    now_ms: i64,
    refuses: &dyn Fn(&str) -> Option<String>,
) -> RoutingDecision {
    match gateway_state_dir() {
        Some(directory) => aidp_gateway_sessions::routing::route_and_record(
            &directory,
            config,
            request,
            &aidp_gateway_base::ids::new_id(),
            now_ms,
            refuses,
        ),
        None => {
            aidp_gateway_sessions::routing::preview_screened(None, config, request, now_ms, refuses)
        }
    }
}

fn list_agents(ctx: &Ctx) -> anyhow::Result<CommandOutput> {
    let mut out = vec![];
    if let Some(dir) = agents_dir(ctx) {
        if dir.exists() {
            for entry in walkdir::WalkDir::new(&dir)
                .max_depth(1)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                let is_markdown = entry
                    .path()
                    .extension()
                    .map(|x| x == AGENT_EXTENSION)
                    .unwrap_or(false);
                if !is_markdown {
                    continue;
                }
                if let Some(name) = entry.path().file_stem().and_then(|s| s.to_str()) {
                    out.push(RegisteredAgent {
                        name: name.to_string(),
                        path: entry.path().to_path_buf(),
                    });
                }
            }
        }
    }
    Ok(CommandOutput::text(serde_json::to_string(&out)?))
}

/// The provider of a delegated task and its launch: the mapped model, the persona, the mode.
/// Refuses an unknown provider and one with no runner.
pub(crate) fn delegated_launch(
    config: &ProvidersConfig,
    delegation: &DelegationRequest<'_>,
) -> anyhow::Result<(std::sync::Arc<dyn AgentProvider>, AgentSpec)> {
    let DelegationRequest {
        provider,
        tier,
        permission_mode,
        persona,
        work_dir,
    } = *delegation;
    let request = ResolveRequest {
        launch_override: Some(provider.to_string()),
        tier: Some(tier.to_string()),
        ..ResolveRequest::default()
    };
    let resolved = resolve_provider(&request, config)?;
    let providers = aidp_gateway_sessions::builtin_providers::builtin_providers(
        aidp_gateway_sessions::builtin_providers::production_runner(),
        config,
    );
    let Some(agent_provider) = providers.get(&resolved.provider).cloned() else {
        bail!(
            "provider `{}` has no runner: declare `runner` in its entry",
            resolved.provider
        );
    };
    let all: Vec<std::sync::Arc<dyn AgentProvider>> = providers.into_values().collect();
    let spec = AgentSpec {
        env_remove: aidp_gateway_sessions::builtin_providers::inherited_foreign_env(
            &all,
            agent_provider.as_ref(),
        ),
        work_dir: work_dir.to_path_buf(),
        persona: persona
            .filter(|text| !text.trim().is_empty())
            .map(str::to_string),
        model: Some(
            resolved
                .model
                .unwrap_or_else(|| aidp_agents::claude_alias(tier)),
        ),
        permission_mode,
        headless: true,
        ..AgentSpec::default()
    };
    Ok((agent_provider, spec))
}

/// The mode a `--permission-mode` value names, neutral or legacy spelling.
fn parse_mode(name: &str) -> anyhow::Result<PermissionMode> {
    PermissionMode::parse(name).with_context(|| format!("unknown permission mode `{name}`"))
}

/// The body of a registered agent file, without its front matter.
pub(crate) fn persona_body(source: &str) -> &str {
    split_frontmatter(source).map_or(source, |(_, body)| body)
}

fn read_persona(ctx: &Ctx, name: &str) -> anyhow::Result<String> {
    let directory = agents_dir(ctx).context("no home directory to read registered agents from")?;
    let path = directory.join(format!("{name}.{AGENT_EXTENSION}"));
    let source = std::fs::read_to_string(&path)
        .with_context(|| format!("agent `{name}` is not registered: {}", path.display()))?;
    Ok(persona_body(&source).trim().to_string())
}

fn read_task(prompt: Option<String>, prompt_file: Option<&Path>) -> anyhow::Result<String> {
    let task = match (prompt, prompt_file) {
        (Some(text), _) => text,
        (None, Some(path)) => std::fs::read_to_string(path)
            .with_context(|| format!("task file not readable: {}", path.display()))?,
        (None, None) => crate::stdin::read_to_string()?,
    };
    if task.trim().is_empty() {
        bail!("no task: give --prompt, --prompt-file or the task on stdin");
    }
    Ok(task)
}

/// The last `FAILURE_TAIL_CHARS` characters of what the agent wrote, trimmed.
pub(crate) fn output_tail(output: &str) -> &str {
    aidp_util::text::tail(output.trim(), FAILURE_TAIL_CHARS)
}

fn failure(headline: &str, output: &str) -> anyhow::Error {
    match output_tail(output) {
        "" => anyhow::anyhow!("{headline}"),
        tail => anyhow::anyhow!("{headline}: {tail}"),
    }
}

/// Starts the agent, sends it the task and returns the reply of its first turn; the agent is
/// stopped afterwards. A failed turn, an early exit and a timeout are errors.
pub(crate) fn run_delegated(
    provider: &dyn AgentProvider,
    spec: AgentSpec,
    task: &str,
    timeout: Duration,
) -> anyhow::Result<String> {
    provider.validate_spec(&spec)?;
    let (events, control) = provider.start(spec)?.split();
    let _guard = RunningAgent::new(control.clone());
    control.send_prompt(task)?;
    let deadline = Instant::now() + timeout;
    let mut written = String::new();
    let outcome = loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break Err(anyhow::anyhow!(
                "the agent did not finish within {} s",
                timeout.as_secs()
            ));
        }
        match events.recv_timeout(left.min(Duration::from_millis(EVENT_POLL_MS))) {
            Ok(AgentEvent::Text { text }) => written.push_str(&text),
            Ok(AgentEvent::TurnEnded {
                is_error, result, ..
            }) => {
                let reply = if result.is_empty() { written } else { result };
                break if is_error {
                    Err(failure("the agent failed", &reply))
                } else {
                    Ok(reply)
                };
            }
            Ok(AgentEvent::Exited { code, .. }) => {
                let status = code.map_or_else(|| "no status".to_string(), |code| code.to_string());
                break Err(failure(
                    &format!("the agent exited ({status}) before ending its turn"),
                    &written,
                ));
            }
            Ok(_) | Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                break Err(failure(
                    "the agent stopped before ending its turn",
                    &written,
                ));
            }
        }
    };
    outcome
}

#[cfg(test)]
#[path = "../../tests/unit/agents_delegation_tests.rs"]
mod agents_delegation_tests;

#[cfg(test)]
#[path = "../../tests/unit/agents_routing_tests.rs"]
mod agents_routing_tests;
