use std::io::Read;
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{bail, Context};

use super::CommandOutput;
use crate::args::AgentsOp;
use crate::ctx::{agents_dir, Ctx};
use crate::models::constants::agent_delegation::{
    AGENT_EXTENSION, EVENT_POLL_MS, FAILURE_TAIL_CHARS, FRONT_MATTER_FENCE,
};
use aidp_agents::{
    resolve_provider, AgentEvent, AgentProvider, AgentSpec, PermissionMode, ProvidersConfig,
    ResolveRequest,
};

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
            let home = ctx.home.as_deref().context("no home directory")?;
            let config = ProvidersConfig::load(home)?;
            let persona = agent.map(|name| read_persona(ctx, &name)).transpose()?;
            let (agent_provider, spec) = delegated_launch(
                &config,
                &provider,
                &model,
                &permission_mode,
                persona.as_deref(),
                &ctx.cwd,
            )?;
            let task = read_task(prompt, prompt_file.as_deref())?;
            let reply = run_delegated(
                agent_provider.as_ref(),
                spec,
                &task,
                Duration::from_secs(timeout_secs),
            )?;
            Ok(CommandOutput::text(reply.trim_end().to_string()))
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
                    out.push(serde_json::json!({"name": name, "path": entry.path()}));
                }
            }
        }
    }
    Ok(CommandOutput::text(
        serde_json::Value::Array(out).to_string(),
    ))
}

/// The provider of a delegated task and its launch: the mapped model, the persona, the mode.
/// Refuses an unknown provider, one with no runner and a mode it does not know.
pub(crate) fn delegated_launch(
    config: &ProvidersConfig,
    provider: &str,
    tier: &str,
    permission_mode: &str,
    persona: Option<&str>,
    work_dir: &Path,
) -> anyhow::Result<(std::sync::Arc<dyn AgentProvider>, AgentSpec)> {
    let request = ResolveRequest {
        launch_override: Some(provider.to_string()),
        tier: Some(tier.to_string()),
        ..ResolveRequest::default()
    };
    let resolved = resolve_provider(&request, config)?;
    let Some(agent_provider) =
        aidp_gateway::builtin_providers::provider_for(config, &resolved.provider)
    else {
        bail!(
            "provider `{}` has no runner: declare `runner` in its entry",
            resolved.provider
        );
    };
    let mode = PermissionMode::parse(permission_mode)
        .with_context(|| format!("unknown permission mode `{permission_mode}`"))?;
    let spec = AgentSpec {
        work_dir: work_dir.to_path_buf(),
        persona: persona
            .filter(|text| !text.trim().is_empty())
            .map(str::to_string),
        model: Some(resolved.model.unwrap_or_else(|| tier.to_string())),
        permission_mode: mode,
        headless: true,
        ..AgentSpec::default()
    };
    Ok((agent_provider, spec))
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
    let handle = provider.start(spec)?;
    handle.send_prompt(task)?;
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
        match handle
            .events()
            .recv_timeout(left.min(Duration::from_millis(EVENT_POLL_MS)))
        {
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
    let _ = handle.cancel();
    outcome
}

#[cfg(test)]
#[path = "../../tests/unit/agents_delegation_tests.rs"]
mod agents_delegation_tests;
