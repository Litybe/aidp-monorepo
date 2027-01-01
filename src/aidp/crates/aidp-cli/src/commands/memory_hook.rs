//! The memory side of an ordinary Claude Code session: context in, journal and lessons out.
//!
//! A hook never fails the session: every error is logged and the hook stays silent.

use super::memory::{hook_embedder, hook_retriever, knowledge_dir, open, Opened};
use super::CommandOutput;
use crate::args::memory::ProjectArg;
use crate::ctx::Ctx;
use crate::models::constants::memory_hook::{
    DEADLINE_POLL_MS, DISTILL_LEDGER_FILE, DISTILL_LOG_FILE, DISTILL_SCRATCH_DIR, ENV_DISTILLING,
    ENV_DISTILLING_VALUE, ENV_PIPELINE_RUN, EVENT_PROMPT_SUBMIT, EVENT_SESSION_START,
    EVENT_SUBAGENT_START, GENERIC_AGENT_TYPE, GIT_DIR, HOOK_DEADLINE_CAP, LEDGER_LOCK_EXTENSION,
    NO_PROVIDER, TRANSCRIPT_CURSOR_DIR, TRANSCRIPT_CURSOR_MAX_AGE,
};
use crate::models::enums::memory_hook_event::MemoryHookEvent;
use crate::models::hook_payload::HookPayload;
use crate::models::hook_reply::HookReply;
use aidp_agents::CompletionRequest;
use aidp_core::models::process::ProcessSpec;
use aidp_core::process_runner::ProcessRunner;
use aidp_core::Format;
use aidp_memory::agent_knowledge::agent_knowledge;
use aidp_memory::context::route_in_text;
use aidp_memory::distill::{distill_prompt, proposals_from_reply, should_distill};
use aidp_memory::models::constants::paths::{MEMORY_DIR, PROPOSALS_FILE};
use aidp_memory::models::constants::sessions::JOURNAL_DIR;
use aidp_memory::models::enums::DistillTrigger;
use aidp_memory::models::session_journal::SessionJournal;
use aidp_memory::models::transcript_cursor::TranscriptCursor;
use aidp_memory::session_journal::read_transcript_from;
use aidp_memory::text::short_hash;
use aidp_memory::MemoryManager;
use aidp_unity::models::constants::bridge::TEMP_EXTENSION;
use anyhow::Context;
use std::collections::BTreeMap;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// True once `elapsed` has reached `deadline`: a locked database must never hold a session.
pub(super) fn deadline_passed(elapsed: Duration, deadline: Duration) -> bool {
    elapsed >= deadline.min(HOOK_DEADLINE_CAP)
}

/// Answers one hook event; silent on any failure and inside pipelines.
pub fn run(ctx: &Ctx, event: MemoryHookEvent) -> CommandOutput {
    if [ENV_PIPELINE_RUN, ENV_DISTILLING]
        .iter()
        .any(|name| std::env::var_os(name).is_some())
    {
        return CommandOutput::empty();
    }
    let started = Instant::now();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(DEADLINE_POLL_MS));
        if deadline_passed(
            started.elapsed(),
            aidp_core::settings::current().agents.hook_deadline(),
        ) {
            tracing::warn!("memory hook deadline reached");
            std::process::exit(0);
        }
    });
    ctx.apply_vault_settings();
    match handle(ctx, event) {
        Ok(Some((name, context))) => match serde_json::to_value(HookReply::new(name, context)) {
            Ok(reply) => CommandOutput::json(Some(Format::JsonCompact), reply),
            Err(error) => {
                tracing::warn!(%error, "memory hook reply not serialised");
                CommandOutput::empty()
            }
        },
        Ok(None) => CommandOutput::empty(),
        Err(error) => {
            tracing::warn!(%error, "memory hook failed");
            CommandOutput::empty()
        }
    }
}

fn handle(ctx: &Ctx, event: MemoryHookEvent) -> anyhow::Result<Option<(&'static str, String)>> {
    let raw = crate::read_stdin_to_string()?;
    let payload: HookPayload = serde_json::from_str(&raw)?;
    let project = ProjectArg {
        project: Some(payload.cwd.clone()),
    };
    let opened = open(ctx, &project, false)?;
    if event == MemoryHookEvent::SubagentStart {
        return subagent_knowledge(&opened, &payload);
    }
    let manager = MemoryManager::new(&opened.store);
    let key = opened.project.key.as_str();
    let answer = match event {
        MemoryHookEvent::SessionStart => (EVENT_SESSION_START, manager.session_digest(key)?),
        MemoryHookEvent::Prompt => (
            EVENT_PROMPT_SUBMIT,
            manager.prompt_recall(
                key,
                payload.prompt.as_deref().unwrap_or_default(),
                hook_embedder().as_deref(),
            )?,
        ),
        MemoryHookEvent::SubagentStart => return Ok(None),
        MemoryHookEvent::Stop => {
            record_session(ctx, &opened, &payload, DistillTrigger::Turn)?;
            return Ok(None);
        }
        MemoryHookEvent::PreCompact | MemoryHookEvent::SessionEnd => {
            record_session(ctx, &opened, &payload, DistillTrigger::Boundary)?;
            return Ok(None);
        }
    };
    Ok((!answer.1.is_empty()).then_some(answer))
}

fn subagent_knowledge(
    opened: &Opened,
    payload: &HookPayload,
) -> anyhow::Result<Option<(&'static str, String)>> {
    let agent_type = payload
        .agent_type
        .as_deref()
        .filter(|agent| !agent.trim().is_empty())
        .unwrap_or(GENERIC_AGENT_TYPE);
    if !opened.known_root {
        return Ok(None);
    }
    let prompt = payload.prompt.as_deref().or(payload.description.as_deref());
    let route = prompt.and_then(route_in_text);
    let context = agent_knowledge(
        hook_retriever(opened).as_ref(),
        &opened.project.key,
        agent_type,
        prompt,
        route,
        aidp_core::settings::current().memory.hook_max_chars(),
    )?;
    Ok((!context.is_empty()).then_some((EVENT_SUBAGENT_START, context)))
}

fn record_session(
    ctx: &Ctx,
    opened: &Opened,
    payload: &HookPayload,
    trigger: DistillTrigger,
) -> anyhow::Result<()> {
    let Some(transcript) = payload.transcript_path.as_deref() else {
        return Ok(());
    };
    if !opened.known_root || !opened.project.root.join(GIT_DIR).exists() {
        return Ok(());
    }
    let cursor_path = memory_dir()?
        .join(TRANSCRIPT_CURSOR_DIR)
        .join(format!("{}.json", short_hash(transcript)));
    let previous: Option<TranscriptCursor> = std::fs::read_to_string(&cursor_path)
        .ok()
        .and_then(|content| serde_json::from_str(&content).ok());
    let cursor = read_transcript_from(Path::new(transcript), previous)?;
    let journal = &cursor.journal;
    if !journal.worth_keeping() {
        return Ok(());
    }
    let Some(knowledge) = knowledge_dir(ctx, opened) else {
        return Ok(());
    };
    let target = knowledge.join(JOURNAL_DIR).join(journal.relative_path());
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    write_whole(&target, journal.render(&opened.project.key).as_bytes())?;
    if let Some(parent) = cursor_path.parent() {
        std::fs::create_dir_all(parent)?;
        prune_stale_cursors(parent);
    }
    write_whole(&cursor_path, &serde_json::to_vec(&cursor)?)?;
    launch_distill_if_due(ctx.runner.as_ref(), payload, journal, &target, trigger)
}

/// Deletes the transcript cursors untouched for [`TRANSCRIPT_CURSOR_MAX_AGE`]; errors are ignored.
fn prune_stale_cursors(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let stale = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|age| age > TRANSCRIPT_CURSOR_MAX_AGE);
        if stale {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Writes through a temporary file and a rename, so the deadline exit never leaves half a file.
fn write_whole(path: &Path, content: &[u8]) -> std::io::Result<()> {
    let temporary = path.with_extension(TEMP_EXTENSION);
    std::fs::write(&temporary, content)?;
    std::fs::rename(&temporary, path)
}

fn memory_dir() -> anyhow::Result<PathBuf> {
    Ok(aidp_gateway::paths::state_dir()?.join(MEMORY_DIR))
}

fn launch_distill_if_due(
    runner: &dyn ProcessRunner,
    payload: &HookPayload,
    journal: &SessionJournal,
    note: &Path,
    trigger: DistillTrigger,
) -> anyhow::Result<()> {
    claim_distill(
        &memory_dir()?.join(DISTILL_LEDGER_FILE),
        &journal.session_id,
        journal.prompt_count,
        trigger,
        || {
            let mut spec = detached_distill_spec(&journal.session_id, note, &payload.cwd)?;
            spec.envs
                .insert(ENV_DISTILLING.to_string(), ENV_DISTILLING_VALUE.to_string());
            spec.detached = true;
            spec.owned_process_group = cfg!(windows);
            runner.spawn(&spec).context("extraction not started")?;
            Ok(())
        },
    )
}

/// Launches the extraction when due, then records it, so a failed launch is retried.
/// The lock file keeps two hooks from losing each other's entry.
fn claim_distill(
    ledger_path: &Path,
    session: &str,
    prompt_count: usize,
    trigger: DistillTrigger,
    launch: impl FnOnce() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    if let Some(parent) = ledger_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(ledger_path.with_extension(LEDGER_LOCK_EXTENSION))?;
    lock.lock()?;
    let unreadable = || format!("distill ledger not readable: {}", ledger_path.display());
    let mut ledger: BTreeMap<String, usize> = match std::fs::read_to_string(ledger_path) {
        Ok(content) => serde_json::from_str(&content).with_context(unreadable)?,
        Err(error) if error.kind() == ErrorKind::NotFound => BTreeMap::new(),
        Err(error) => return Err(error).with_context(unreadable),
    };
    let already = ledger.get(session).copied().unwrap_or(0);
    if !should_distill(trigger, prompt_count, already) {
        return Ok(());
    }
    launch()?;
    ledger.insert(session.to_string(), prompt_count);
    write_whole(ledger_path, &serde_json::to_vec(&ledger)?)?;
    Ok(())
}

/// The characters PowerShell reads as a single quote: straight and typographic.
#[cfg(any(windows, test))]
const POWERSHELL_QUOTES: [char; 5] = ['\'', '\u{2018}', '\u{2019}', '\u{201A}', '\u{201B}'];

#[cfg(any(windows, test))]
fn powershell_literal(text: &str) -> String {
    let mut literal = String::from('\'');
    for character in text.chars() {
        if POWERSHELL_QUOTES.contains(&character) {
            literal.push(character);
        }
        literal.push(character);
    }
    literal.push('\'');
    literal
}

/// One argument of a Windows command line: backslashes before a quote are doubled.
#[cfg(any(windows, test))]
fn windows_argument(text: &str) -> String {
    let mut argument = String::from('"');
    let mut backslashes = 0;
    for character in text.chars() {
        match character {
            '\\' => backslashes += 1,
            '"' => {
                argument.extend(std::iter::repeat_n('\\', backslashes + 1));
                backslashes = 0;
            }
            _ => backslashes = 0,
        }
        argument.push(character);
    }
    argument.extend(std::iter::repeat_n('\\', backslashes));
    argument.push('"');
    argument
}

#[cfg(any(windows, test))]
fn distill_script(executable: &str, session: &str, note: &str, cwd: &str) -> String {
    let arguments = format!(
        "memory distill --session {} --journal {} --project {}",
        windows_argument(session),
        windows_argument(note),
        windows_argument(cwd)
    );
    format!(
        "Start-Process -WindowStyle Hidden -FilePath {} -ArgumentList {}",
        powershell_literal(executable),
        powershell_literal(&arguments)
    )
}

/// A plain child would keep the pipes of the hook open on Windows, so `Start-Process` launches it.
#[cfg(windows)]
fn detached_distill_spec(session: &str, note: &Path, cwd: &str) -> anyhow::Result<ProcessSpec> {
    let script = distill_script(
        &std::env::current_exe()?.to_string_lossy(),
        session,
        &note.to_string_lossy(),
        cwd,
    );
    Ok(
        ProcessSpec::new(aidp_core::settings::current().programs.powershell()).args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &script,
        ]),
    )
}

#[cfg(not(windows))]
fn detached_distill_spec(session: &str, note: &Path, cwd: &str) -> anyhow::Result<ProcessSpec> {
    Ok(
        ProcessSpec::new(std::env::current_exe()?.to_string_lossy()).args([
            "memory",
            "distill",
            "--session",
            session,
            "--journal",
            &note.to_string_lossy(),
            "--project",
            cwd,
        ]),
    )
}

/// Extracts the durable memories of a journal; the outcome is appended to the extraction log.
pub fn distill(
    ctx: &Ctx,
    journal: &Path,
    session: &str,
    project: &ProjectArg,
) -> anyhow::Result<CommandOutput> {
    let outcome = distill_inner(ctx, journal, session, project);
    let line = match &outcome {
        Ok(report) => format!("{session} ok {report}\n"),
        Err(error) => format!("{session} failed {error:#}\n"),
    };
    if let Ok(mut log) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(memory_dir()?.join(DISTILL_LOG_FILE))
    {
        let _ = log.write_all(line.as_bytes());
    }
    let report = outcome?;
    Ok(CommandOutput::json(Some(Format::JsonCompact), report))
}

fn distill_inner(
    ctx: &Ctx,
    journal: &Path,
    session: &str,
    project: &ProjectArg,
) -> anyhow::Result<serde_json::Value> {
    let opened = open(ctx, project, false)?;
    let note = std::fs::read_to_string(journal)
        .with_context(|| format!("journal not readable: {}", journal.display()))?;
    let scratch = memory_dir()?
        .join(DISTILL_SCRATCH_DIR)
        .join(short_hash(session));
    std::fs::create_dir_all(&scratch)?;
    let result = (|| {
        let reply = ask_model(&distill_prompt(&note), &scratch)?;
        let target = scratch.join(PROPOSALS_FILE);
        std::fs::write(&target, proposals_from_reply(&reply, session)?)?;
        let report = MemoryManager::new(&opened.store).ingest(&opened.project.key, &target)?;
        Ok(serde_json::to_value(report)?)
    })();
    let _ = std::fs::remove_dir_all(&scratch);
    result
}

fn ask_model(prompt: &str, scratch: &Path) -> anyhow::Result<String> {
    let provider = aidp_gateway::builtin_providers::default_provider().context(NO_PROVIDER)?;
    let settings = aidp_core::settings::current();
    let request = CompletionRequest {
        prompt: prompt.to_string(),
        model: settings.agents.distill_model().to_string(),
        work_dir: scratch.to_string_lossy().to_string(),
        env: vec![(ENV_DISTILLING.to_string(), ENV_DISTILLING_VALUE.to_string())],
        timeout: settings.agents.distill_timeout(),
    };
    Ok(provider.complete(&request)?)
}

#[cfg(test)]
#[path = "../../tests/unit/memory_hook_tests.rs"]
mod tests;
