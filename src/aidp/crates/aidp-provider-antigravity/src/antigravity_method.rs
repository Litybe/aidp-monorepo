//! The working method of an Antigravity session: a managed block in agy-fast's local rules, else the first message.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use aidp_agents::AgentSpec;

use crate::models::constants::agentic_method::{
    AGENTIC_METHOD, BLOCK_END, BLOCK_START, FRONTMATTER_DELIMITER, GEMINI_HOME_DIR,
    GEMINI_HOME_ENV, LOCAL_RULES_FILE, PLUGIN_ABSENT_LOG, PLUGIN_DIR_PARTS, RULES_DIR,
    RULES_FRONTMATTER, RULES_NOT_ALWAYS_ON, RULES_WRITE_FAILED_LOG, TEMP_RULES_PREFIX,
    TRIGGER_ALWAYS_ON,
};
use crate::models::constants::antigravity_launch::PERSONA_SEPARATOR;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// The local rules file content once the managed block holds the method: created, replaced in place or appended.
/// Only the last complete start/end pair is replaced; an orphan marker is left alone.
pub fn merge_method_block(existing: Option<&str>) -> String {
    let block = format!("{BLOCK_START}\n{AGENTIC_METHOD}\n{BLOCK_END}");
    let Some(existing) = existing else {
        return format!("{RULES_FRONTMATTER}\n\n{block}\n");
    };
    if let Some(end_at) = existing.rfind(BLOCK_END) {
        if let Some(start) = existing[..end_at].rfind(BLOCK_START) {
            let end = end_at + BLOCK_END.len();
            return format!("{}{block}{}", &existing[..start], &existing[end..]);
        }
    }
    format!("{}\n\n{block}\n", existing.trim_end())
}

/// Makes `<plugin_dir>/rules/AGENTS.local.md` hold the method, writing atomically and only on change.
/// A non-empty file that is not `trigger: always_on` is left untouched and refused.
pub fn ensure_method_rules(plugin_dir: &Path) -> io::Result<()> {
    let rules_dir = plugin_dir.join(RULES_DIR);
    let file = rules_dir.join(LOCAL_RULES_FILE);
    let existing = match std::fs::read_to_string(&file) {
        Ok(content) => Some(content),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    if existing
        .as_deref()
        .is_some_and(|content| !content.trim().is_empty() && !is_always_on(content))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            RULES_NOT_ALWAYS_ON,
        ));
    }
    let existing = existing.filter(|content| !content.trim().is_empty());
    let merged = merge_method_block(existing.as_deref());
    if existing.as_deref() == Some(merged.as_str()) {
        return Ok(());
    }
    std::fs::create_dir_all(&rules_dir)?;
    let temp = rules_dir.join(format!(
        "{TEMP_RULES_PREFIX}{}-{}",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&temp, merged).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })?;
    std::fs::rename(&temp, &file).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })
}

/// Whether the leading frontmatter of a rules file holds `trigger: always_on`.
fn is_always_on(content: &str) -> bool {
    let mut lines = content.lines();
    lines
        .next()
        .is_some_and(|line| line.trim() == FRONTMATTER_DELIMITER)
        && lines
            .take_while(|line| line.trim() != FRONTMATTER_DELIMITER)
            .any(|line| line.trim() == TRIGGER_ALWAYS_ON)
}

/// The agy-fast plugin directory: `GEMINI_HOME` (spec env, then process env), else `<home>/.gemini`.
fn plugin_dir(spec: &AgentSpec) -> Option<PathBuf> {
    plugin_dir_from(
        spec.env.get(GEMINI_HOME_ENV).map(String::as_str),
        std::env::var(GEMINI_HOME_ENV).ok().as_deref(),
        aidp_core::vault::home_dir(),
    )
}

/// [`plugin_dir`] from its candidates; an empty or relative `GEMINI_HOME` is ignored.
fn plugin_dir_from(
    spec_home: Option<&str>,
    process_home: Option<&str>,
    home: Option<PathBuf>,
) -> Option<PathBuf> {
    let gemini_home = [spec_home, process_home]
        .into_iter()
        .flatten()
        .map(str::trim)
        .map(Path::new)
        .find(|path| path.is_absolute())
        .map(Path::to_path_buf)
        .or_else(|| home.map(|home| home.join(GEMINI_HOME_DIR)))?;
    Some(
        PLUGIN_DIR_PARTS
            .iter()
            .fold(gemini_home, |path, part| path.join(part)),
    )
}

/// The persona of a first turn: with the method in front when the plugin cannot carry it and the process is not resumed.
pub fn antigravity_first_persona(spec: &AgentSpec) -> Option<String> {
    first_persona(spec, plugin_dir(spec).as_deref())
}

/// [`antigravity_first_persona`] against an explicit plugin directory.
pub fn first_persona(spec: &AgentSpec, plugin_dir: Option<&Path>) -> Option<String> {
    let persona = spec
        .persona
        .as_deref()
        .filter(|persona| !persona.trim().is_empty());
    let method = spec.agentic_method && !method_in_plugin(plugin_dir);
    let method = (method && spec.resume_session_id.is_none()).then_some(AGENTIC_METHOD);
    let parts: Vec<&str> = [method, persona].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(PERSONA_SEPARATOR))
}

fn method_in_plugin(plugin_dir: Option<&Path>) -> bool {
    let Some(dir) = plugin_dir.filter(|dir| dir.is_dir()) else {
        tracing::debug!("{PLUGIN_ABSENT_LOG}");
        return false;
    };
    match ensure_method_rules(dir) {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(%error, "{RULES_WRITE_FAILED_LOG}");
            false
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/antigravity_method_tests.rs"]
mod tests;
