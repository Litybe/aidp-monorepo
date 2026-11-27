use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use aidp_agents::config::{CLAUDE_PROVIDER, GEMINI_PROGRAM};
use aidp_agents::{
    resolve_provider, GeminiApprovalMode, ProviderRunner, ProvidersConfig, ResolveRequest,
};
use anyhow::{bail, Context};

use super::CommandOutput;
use crate::args::AgentsOp;
use crate::ctx::{claude_agents_dir, Ctx};
use crate::models::constants::agent_delegation::{
    AGENT_EXTENSION, APPROVAL_MODE_FLAG, FRONT_MATTER_FENCE, MODEL_FLAG, OUTPUT_FORMAT_FLAG,
    OUTPUT_FORMAT_TEXT, PERMISSION_MODE_FLAG, PERSONA_FLAG, PERSONA_SEPARATOR, POLL_MS, PRINT_FLAG,
    REPLY_FILE_PREFIX,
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
            let launch = delegated_launch(
                &config,
                &provider,
                &model,
                &permission_mode,
                persona.as_deref(),
            )?;
            let task = read_task(prompt, prompt_file.as_deref())?;
            let reply = run_delegated(&launch, &task, &ctx.cwd, timeout_secs)?;
            Ok(CommandOutput::text(reply.trim_end().to_string()))
        }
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

fn exit_error(launch: &DelegatedLaunch, status: std::process::ExitStatus) -> anyhow::Error {
    if launch.runner == ProviderRunner::Gemini && status.code() == Some(EXIT_AUTHENTICATION) {
        return anyhow::anyhow!(AUTHENTICATION_MESSAGE);
    }
    anyhow::anyhow!("{} exited with {status}", launch.program)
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
        ProviderRunner::Claude => aidp_gateway::sessions::claude_command(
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
                Err(exit_error(launch, status))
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
