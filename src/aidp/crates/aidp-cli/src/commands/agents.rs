use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use aidp_agents::config::{CLAUDE_PROVIDER, GEMINI_PROGRAM};
use aidp_agents::models::constants::routing::AUTO_PROVIDER;
use aidp_agents::{
    resolve_provider, GeminiApprovalMode, ProviderRunner, ProviderSignals, ProvidersConfig,
    ResolveRequest, RouteKind, RouteRequest, RoutingDecision,
};
use anyhow::{bail, Context};

use super::CommandOutput;
use crate::args::AgentsOp;
use crate::ctx::{claude_agents_dir, Ctx};
use crate::models::constants::agent_delegation::{
    AGENT_EXTENSION, APPROVAL_MODE_FLAG, DEFAULT_ROLE, FAILURE_TAIL_CHARS, FRONT_MATTER_FENCE,
    MODEL_FLAG, OUTPUT_FORMAT_FLAG, OUTPUT_FORMAT_TEXT, PERMISSION_MODE_FLAG, PERSONA_FLAG,
    PERSONA_SEPARATOR, POLL_MS, PRINT_FLAG, REPLY_FILE_PREFIX,
};
use crate::models::delegated_launch::DelegatedLaunch;
use aidp_gateway::models::constants::gemini::{AUTHENTICATION_MESSAGE, EXIT_AUTHENTICATION};

const MARKDOWN_EXTENSION: &str = "md";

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
        } => {
            let config = match &ctx.home {
                Some(home) => ProvidersConfig::load(home)?,
                None => ProvidersConfig::default(),
            };
            let persona = agent
                .as_deref()
                .map(|name| read_persona(ctx, name))
                .transpose()?;
            let explicit = (provider != AUTO_PROVIDER)
                .then(|| {
                    delegated_launch(
                        &config,
                        &provider,
                        &model,
                        &permission_mode,
                        persona.as_deref(),
                    )
                })
                .transpose()?;
            let task = read_task(prompt, prompt_file.as_deref())?;
            let launch = match explicit {
                Some(launch) => launch,
                None => {
                    let request = route_request(
                        agent.as_deref().unwrap_or(DEFAULT_ROLE),
                        &model,
                        RouteKind::Delegation,
                        None,
                        None,
                        &task,
                    );
                    let decision = route_delegation(&config, &request, ctx.clock.now_ms());
                    tracing::info!(
                        rule = decision.rule,
                        provider = decision.chosen,
                        "auto provider chosen"
                    );
                    delegated_launch(
                        &config,
                        &decision.chosen,
                        &model,
                        &permission_mode,
                        persona.as_deref(),
                    )?
                }
            };
            let reply = run_delegated(&launch, &task, &ctx.cwd, timeout_secs)?;
            Ok(CommandOutput::text(reply.trim_end().to_string()))
        }
        AgentsOp::Route {
            role,
            model,
            kind,
            template,
            stage,
            prompt,
            prompt_file,
        } => {
            let config = match &ctx.home {
                Some(home) => ProvidersConfig::load(home)?,
                None => ProvidersConfig::default(),
            };
            let text = match (prompt, prompt_file.as_deref()) {
                (Some(text), _) => text,
                (None, Some(path)) => std::fs::read_to_string(path)
                    .with_context(|| format!("prompt file not readable: {}", path.display()))?,
                (None, None) => String::new(),
            };
            let request = route_request(
                &role,
                &model,
                kind.into_kind(),
                template.as_deref(),
                stage.as_deref(),
                &text,
            );
            let decision = preview_route(
                &config,
                &request,
                gateway_state_dir().as_deref(),
                ctx.clock.now_ms(),
            );
            Ok(CommandOutput::text(serde_json::to_string_pretty(
                &decision,
            )?))
        }
    }
}

/// The state dir of the gateway, when this machine has one.
fn gateway_state_dir() -> Option<PathBuf> {
    aidp_gateway::paths::state_dir().ok()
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

/// The decision the matrix takes for `request`, from the persisted quota state of `state_dir`
/// when there is one, else from an empty one. Nothing is written.
pub(crate) fn preview_route(
    config: &ProvidersConfig,
    request: &RouteRequest,
    state_dir: Option<&Path>,
    now_ms: i64,
) -> RoutingDecision {
    let signals = match state_dir {
        Some(directory) => aidp_gateway::routing::signals_from_state_dir(directory, now_ms),
        None => ProviderSignals {
            now_ms,
            ..ProviderSignals::default()
        },
    };
    aidp_agents::route(request, config, &signals)
}

/// The decision for a delegated task: as the preview, and appended to the decision log of the
/// gateway state dir when this machine has one.
fn route_delegation(
    config: &ProvidersConfig,
    request: &RouteRequest,
    now_ms: i64,
) -> RoutingDecision {
    match gateway_state_dir() {
        Some(directory) => aidp_gateway::routing::route_and_record(
            &directory,
            config,
            request,
            &aidp_gateway::ids::new_id(),
            now_ms,
        ),
        None => preview_route(config, request, None, now_ms),
    }
}

fn list_agents(ctx: &Ctx) -> anyhow::Result<CommandOutput> {
    let mut out = vec![];
    if let Some(dir) = claude_agents_dir(ctx) {
        if dir.exists() {
            for entry in walkdir::WalkDir::new(&dir)
                .max_depth(1)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                let is_markdown = entry
                    .path()
                    .extension()
                    .map(|x| x == MARKDOWN_EXTENSION)
                    .unwrap_or(false);
                if !is_markdown {
                    continue;
                }
                if let Some(name) = entry.path().file_stem().and_then(|s| s.to_str()) {
                    out.push(serde_json::json!({"name": name, "path": entry.path()}));
                }
            }
        }
    }
    Ok(CommandOutput::text(
        serde_json::Value::Array(out).to_string(),
    ))
}

/// The launch of a task on `provider`: its mapped model, its environment, the persona.
/// Refuses an unknown provider and one that runs on neither Claude Code nor the Gemini CLI.
pub(crate) fn delegated_launch(
    config: &ProvidersConfig,
    provider: &str,
    tier: &str,
    permission_mode: &str,
    persona: Option<&str>,
) -> anyhow::Result<DelegatedLaunch> {
    let request = ResolveRequest {
        launch_override: Some(provider.to_string()),
        tier: Some(tier.to_string()),
        ..ResolveRequest::default()
    };
    let resolved = resolve_provider(&request, config)?;
    let persona = persona.filter(|text| !text.trim().is_empty());
    let model = resolved.model.unwrap_or_else(|| tier.to_string());
    let environment: Vec<(String, String)> = resolved.env.into_iter().collect();
    if config.runs_on_gemini(&resolved.provider) {
        let mut arguments = vec![
            OUTPUT_FORMAT_FLAG.to_string(),
            OUTPUT_FORMAT_TEXT.to_string(),
            MODEL_FLAG.to_string(),
            model,
            APPROVAL_MODE_FLAG.to_string(),
            GeminiApprovalMode::for_permission_mode(permission_mode)
                .as_str()
                .to_string(),
        ];
        if let Some(entry) = config.entries.get(&resolved.provider) {
            arguments.extend(entry.args.iter().cloned());
        }
        return Ok(DelegatedLaunch {
            runner: ProviderRunner::Gemini,
            program: config
                .program_for(&resolved.provider)
                .unwrap_or_else(|| GEMINI_PROGRAM.to_string()),
            arguments,
            environment,
            persona_prefix: persona.map(str::to_string),
        });
    }
    if !config.runs_on_claude(&resolved.provider) {
        bail!(
            "provider `{}` does not run on Claude Code or the Gemini CLI: declare `\"runner\": \"claude\"` or `\"runner\": \"gemini\"` in its entry",
            resolved.provider
        );
    }
    let mut arguments = vec![
        PRINT_FLAG.to_string(),
        MODEL_FLAG.to_string(),
        model,
        PERMISSION_MODE_FLAG.to_string(),
        permission_mode.to_string(),
        OUTPUT_FORMAT_FLAG.to_string(),
        OUTPUT_FORMAT_TEXT.to_string(),
    ];
    if let Some(persona) = persona {
        arguments.push(PERSONA_FLAG.to_string());
        arguments.push(persona.to_string());
    }
    Ok(DelegatedLaunch {
        runner: ProviderRunner::Claude,
        program: CLAUDE_PROVIDER.to_string(),
        arguments,
        environment,
        persona_prefix: None,
    })
}

/// The body of a registered agent file, without its front matter.
pub(crate) fn persona_body(source: &str) -> &str {
    let Some(after_opening) = source.strip_prefix(FRONT_MATTER_FENCE).and_then(|rest| {
        rest.strip_prefix("\r\n")
            .or_else(|| rest.strip_prefix('\n'))
    }) else {
        return source;
    };
    let mut offset = 0;
    for line in after_opening.split_inclusive('\n') {
        offset += line.len();
        if line.trim_end() == FRONT_MATTER_FENCE {
            return &after_opening[offset..];
        }
    }
    source
}

fn read_persona(ctx: &Ctx, name: &str) -> anyhow::Result<String> {
    let directory =
        claude_agents_dir(ctx).context("no home directory to read registered agents from")?;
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
        (None, None) => {
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text)?;
            text
        }
    };
    if task.trim().is_empty() {
        bail!("no task: give --prompt, --prompt-file or the task on stdin");
    }
    Ok(task)
}

fn reply_path() -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default();
    std::env::temp_dir().join(format!(
        "{REPLY_FILE_PREFIX}-{}-{stamp}.txt",
        std::process::id()
    ))
}

/// The last `FAILURE_TAIL_CHARS` characters of what the agent wrote, trimmed.
pub(crate) fn output_tail(output: &str) -> &str {
    let trimmed = output.trim();
    let start = trimmed
        .char_indices()
        .rev()
        .nth(FAILURE_TAIL_CHARS - 1)
        .map_or(0, |(index, _)| index);
    &trimmed[start..]
}

fn exit_error(
    launch: &DelegatedLaunch,
    status: std::process::ExitStatus,
    output: &str,
) -> anyhow::Error {
    if launch.runner == ProviderRunner::Gemini && status.code() == Some(EXIT_AUTHENTICATION) {
        return anyhow::anyhow!(AUTHENTICATION_MESSAGE);
    }
    let tail = output_tail(output);
    if tail.is_empty() {
        return anyhow::anyhow!("{} exited with {status}", launch.program);
    }
    anyhow::anyhow!("{} exited with {status}: {tail}", launch.program)
}

/// Runs the task to its end and returns the agent's final reply; stderr passes through.
fn run_delegated(
    launch: &DelegatedLaunch,
    task: &str,
    cwd: &Path,
    timeout_secs: u64,
) -> anyhow::Result<String> {
    let reply_path = reply_path();
    let mut command = match launch.runner {
        ProviderRunner::Claude => aidp_gateway::claude_provider::claude_command(
            &launch.arguments,
            &cwd.to_string_lossy(),
            &launch.environment,
        )?,
        ProviderRunner::Gemini => aidp_gateway::gemini_provider::gemini_command(
            &launch.program,
            &launch.arguments,
            cwd,
            &launch.environment,
        )?,
    };
    command
        .stdout(Stdio::from(std::fs::File::create(&reply_path)?))
        .stderr(Stdio::inherit());
    let mut child = command
        .spawn()
        .with_context(|| format!("{} not started", launch.program))?;
    if let Some(mut stdin) = child.stdin.take() {
        match &launch.persona_prefix {
            Some(persona) => {
                stdin.write_all(format!("{persona}{PERSONA_SEPARATOR}{task}").as_bytes())?
            }
            None => stdin.write_all(task.as_bytes())?,
        }
    }
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    let outcome = loop {
        if let Some(status) = child.try_wait()? {
            break if status.success() {
                Ok(std::fs::read_to_string(&reply_path)?)
            } else {
                Err(exit_error(
                    launch,
                    status,
                    &std::fs::read_to_string(&reply_path).unwrap_or_default(),
                ))
            };
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            break Err(anyhow::anyhow!(
                "the agent did not finish within {timeout_secs} s"
            ));
        }
        std::thread::sleep(Duration::from_millis(POLL_MS));
    };
    let _ = std::fs::remove_file(&reply_path);
    outcome
}

#[cfg(test)]
#[path = "../../tests/unit/agents_delegation_tests.rs"]
mod agents_delegation_tests;

#[cfg(test)]
#[path = "../../tests/unit/agents_routing_tests.rs"]
mod agents_routing_tests;
